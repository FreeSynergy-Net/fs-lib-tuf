//! Pattern: Adapter – tough's `Transport` answered ONLY from the proofs read beforehand. No network, no file: any name
//! that is not in the map is "not found", any address outside the fixed fake base is an error.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use tough::{Bytes, Transport, TransportError, TransportErrorKind, TransportStream, async_trait};
use url::Url;

use crate::limits::METADATA_BASE;

/// The files of one check, by name. Owned and complete before tough starts; never changes.
pub(crate) type Files = Arc<HashMap<String, Vec<u8>>>;

/// The transport over [`Files`].
#[derive(Clone)]
pub(crate) struct MapTransport {
    files: Files,
}

impl MapTransport {
    pub(crate) fn new(files: Files) -> Self {
        Self { files }
    }
}

impl fmt::Debug for MapTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names: Vec<&String> = self.files.keys().collect();
        names.sort();
        f.debug_struct("MapTransport")
            .field("names", &names)
            .finish()
    }
}

#[async_trait]
impl Transport for MapTransport {
    async fn fetch(&self, url: Url) -> Result<TransportStream, TransportError> {
        let name = url
            .as_str()
            .strip_prefix(METADATA_BASE)
            .filter(|name| !name.is_empty() && !name.contains(['/', '?', '#']));
        let Some(name) = name else {
            return Err(TransportError::new(TransportErrorKind::Other, url));
        };
        match self.files.get(name) {
            Some(bytes) => {
                let bytes = Bytes::from(bytes.clone());
                Ok(Box::pin(futures::stream::once(async move { Ok(bytes) })))
            }
            None => Err(TransportError::new(TransportErrorKind::FileNotFound, url)),
        }
    }
}
