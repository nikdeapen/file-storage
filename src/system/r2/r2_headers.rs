use crate::Headers;
use std::collections::HashMap;

/// The headers of an R2 object, split into the fields the SDK takes.
///
/// # Note
/// - Each known header has its own field. Any other header is custom metadata.
#[derive(Clone, Debug, Default)]
pub(in crate::system::r2) struct R2Headers {
    pub(in crate::system::r2) content_type: Option<String>,
    pub(in crate::system::r2) cache_control: Option<String>,
    pub(in crate::system::r2) content_encoding: Option<String>,
    pub(in crate::system::r2) content_disposition: Option<String>,
    pub(in crate::system::r2) content_language: Option<String>,
    pub(in crate::system::r2) metadata: Option<HashMap<String, String>>,
}

impl From<&Headers> for R2Headers {
    fn from(headers: &Headers) -> Self {
        let mut result: Self = Self::default();
        for (name, value) in headers.iter() {
            let field: &mut Option<String> = match name.to_ascii_lowercase().as_str() {
                "content-type" => &mut result.content_type,
                "cache-control" => &mut result.cache_control,
                "content-encoding" => &mut result.content_encoding,
                "content-disposition" => &mut result.content_disposition,
                "content-language" => &mut result.content_language,
                _ => {
                    let metadata = result.metadata.get_or_insert_with(HashMap::default);
                    metadata.insert(name.to_string(), value.to_string());
                    continue;
                }
            };
            *field = Some(value.to_string());
        }
        result
    }
}

impl R2Headers {
    //! Conversion

    /// Converts the fields back to [Headers].
    pub(in crate::system::r2) fn to_headers(&self) -> Headers {
        let mut headers: Headers = Headers::new();
        let known: [(&str, &Option<String>); 5] = [
            ("Content-Type", &self.content_type),
            ("Cache-Control", &self.cache_control),
            ("Content-Encoding", &self.content_encoding),
            ("Content-Disposition", &self.content_disposition),
            ("Content-Language", &self.content_language),
        ];
        for (name, value) in known {
            if let Some(value) = value {
                headers.add_header(name, value.as_str());
            }
        }
        for (name, value) in self.metadata.iter().flatten() {
            headers.add_header(name.as_str(), value.as_str());
        }
        headers
    }
}

#[cfg(test)]
mod tests {
    use super::R2Headers;
    use crate::Headers;

    #[test]
    fn round_trip() {
        let headers: Headers = Headers::new()
            .with_header("content-type", "text/plain")
            .with_header("Cache-Control", "no-cache")
            .with_header("X-Custom", "value");
        let r2: R2Headers = R2Headers::from(&headers);
        assert_eq!(r2.content_type.as_deref(), Some("text/plain"));
        assert_eq!(r2.cache_control.as_deref(), Some("no-cache"));
        assert_eq!(r2.content_encoding, None);
        assert_eq!(r2.metadata.as_ref().map(|m| m.len()), Some(1));
        assert_eq!(r2.to_headers(), headers);
    }

    #[test]
    fn no_headers_have_no_metadata() {
        let r2: R2Headers = R2Headers::from(&Headers::new());
        assert!(r2.metadata.is_none());
        assert!(r2.to_headers().is_empty());
    }
}
