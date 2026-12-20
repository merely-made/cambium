macro_rules! owned_id {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }

            pub fn into_inner(self) -> String {
                self.0
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }
    };
}

owned_id!(ProviderId);
owned_id!(SurfaceId);
owned_id!(SourceKindId);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SurfaceSourceShape {
    None,
    One(SourceKindId),
    Many(SourceKindId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SurfaceDescriptor {
    pub provider_id: ProviderId,
    pub surface_id: SurfaceId,
    pub label: String,
    pub accepted_source: SurfaceSourceShape,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SurfaceAvailability {
    Available,
    Unavailable(SurfaceUnavailableReason),
}

impl SurfaceAvailability {
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SurfaceUnavailableReason {
    Absent,
    Denied,
    Locked,
    Stale,
    Unconfigured,
    Unhealthy,
    Unsupported,
    Other(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_contains_only_stable_data_and_availability_is_typed() {
        let descriptor = SurfaceDescriptor {
            provider_id: ProviderId::from("example.provider"),
            surface_id: SurfaceId::from("example.surface.v1"),
            label: "Example surface".to_owned(),
            accepted_source: SurfaceSourceShape::One(SourceKindId::from("example.source")),
        };

        assert_eq!(descriptor.provider_id.as_str(), "example.provider");
        assert_eq!(descriptor.surface_id.as_str(), "example.surface.v1");
        assert!(SurfaceAvailability::Available.is_available());
        assert!(!SurfaceAvailability::Unavailable(SurfaceUnavailableReason::Locked).is_available());
    }
}
