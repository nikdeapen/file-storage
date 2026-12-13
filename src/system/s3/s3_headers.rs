use crate::Headers;
use std::collections::HashMap;

/// The headers of an S3 object, split into the fields the SDK takes.
///
/// # Note
/// - Each known header has its own field. Any other header is custom metadata.
#[derive(Clone, Debug, Default)]
pub(in crate::system::s3) struct S3Headers {
    pub(in crate::system::s3) content_type: Option<String>,
    pub(in crate::system::s3) cache_control: Option<String>,
    pub(in crate::system::s3) content_encoding: Option<String>,
    pub(in crate::system::s3) content_disposition: Option<String>,
    pub(in crate::system::s3) content_language: Option<String>,
    pub(in crate::system::s3) metadata: Option<HashMap<String, String>>,
}

impl From<&Headers> for S3Headers {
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

impl S3Headers {
    //! Conversion

    /// Converts the fields back to [Headers].
    ///
    /// # Note
    /// - Custom metadata is added first so the object's own headers always take precedence.
    pub(in crate::system::s3) fn to_headers(&self) -> Headers {
        let mut headers: Headers = Headers::new();
        for (name, value) in self.metadata.iter().flatten() {
            headers.set_header(name.as_str(), value.as_str());
        }
        let known: [(&str, &Option<String>); 5] = [
            ("Content-Type", &self.content_type),
            ("Cache-Control", &self.cache_control),
            ("Content-Encoding", &self.content_encoding),
            ("Content-Disposition", &self.content_disposition),
            ("Content-Language", &self.content_language),
        ];
        for (name, value) in known {
            if let Some(value) = value {
                headers.set_header(name, value.as_str());
            }
        }
        headers
    }
}

/// Sets the [S3Headers] `headers` on the SDK request `builder`.
///
/// # Note
/// - Each SDK request has its own builder type, with the same setters. So this is a macro.
macro_rules! with_s3_headers {
    ($builder:expr, $headers:expr) => {{
        let headers: $crate::system::s3::S3Headers = $headers;
        $builder
            .set_content_type(headers.content_type)
            .set_cache_control(headers.cache_control)
            .set_content_encoding(headers.content_encoding)
            .set_content_disposition(headers.content_disposition)
            .set_content_language(headers.content_language)
            .set_metadata(headers.metadata)
    }};
}

/// Gets the [S3Headers] of the SDK `output`.
///
/// # Note
/// - Each SDK output has its own type, with the same getters. So this is a macro.
macro_rules! s3_headers_of {
    ($output:expr) => {
        $crate::system::s3::S3Headers {
            content_type: $output.content_type().map(String::from),
            cache_control: $output.cache_control().map(String::from),
            content_encoding: $output.content_encoding().map(String::from),
            content_disposition: $output.content_disposition().map(String::from),
            content_language: $output.content_language().map(String::from),
            metadata: $output.metadata().cloned(),
        }
    };
}

pub(in crate::system::s3) use {s3_headers_of, with_s3_headers};

#[cfg(test)]
mod tests {
    use super::S3Headers;
    use crate::Headers;

    #[test]
    fn round_trip() {
        let headers: Headers = Headers::new()
            .with_header("content-type", "text/plain")
            .with_header("Cache-Control", "no-cache")
            .with_header("X-Custom", "value");
        let s3: S3Headers = S3Headers::from(&headers);
        assert_eq!(s3.content_type.as_deref(), Some("text/plain"));
        assert_eq!(s3.cache_control.as_deref(), Some("no-cache"));
        assert_eq!(s3.content_encoding, None);
        assert_eq!(s3.metadata.as_ref().map(|m| m.len()), Some(1));
        assert_eq!(s3.to_headers(), headers);
    }

    #[test]
    fn no_headers_have_no_metadata() {
        let s3: S3Headers = S3Headers::from(&Headers::new());
        assert!(s3.metadata.is_none());
        assert!(s3.to_headers().is_empty());
    }

    #[test]
    fn custom_metadata_does_not_overwrite_known_headers() {
        let mut metadata: std::collections::HashMap<String, String> =
            std::collections::HashMap::default();
        metadata.insert("content-type".to_string(), "application/evil".to_string());
        metadata.insert("x-custom".to_string(), "ok".to_string());
        let s3: S3Headers = S3Headers {
            content_type: Some("text/plain".to_string()),
            metadata: Some(metadata),
            ..S3Headers::default()
        };
        let headers: Headers = s3.to_headers();
        assert_eq!(headers.get("Content-Type"), Some("text/plain"));
        assert_eq!(headers.get("x-custom"), Some("ok"));
    }
}
