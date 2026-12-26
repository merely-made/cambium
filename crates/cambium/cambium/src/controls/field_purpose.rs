//! What a person puts into a field, in the words that HTML and WCAG 1.3.5 have for it.

macro_rules! purposes {
    ($($purpose:ident $token:literal,)*) => {
        /// What about the person a field asks for. Programs that fill in forms go by this.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum FieldPurpose {
            $($purpose,)*
        }

        impl FieldPurpose {
            pub const ALL: &[Self] = &[$(Self::$purpose,)*];

            /// The word for it, as an `autocomplete` attribute has it.
            pub const fn token(self) -> &'static str {
                match self {
                    $(Self::$purpose => $token,)*
                }
            }

            pub fn from_token(token: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|purpose| purpose.token() == token)
            }
        }
    };
}

purposes! {
    Name "name",
    HonorificPrefix "honorific-prefix",
    GivenName "given-name",
    AdditionalName "additional-name",
    FamilyName "family-name",
    HonorificSuffix "honorific-suffix",
    Nickname "nickname",
    OrganizationTitle "organization-title",
    Username "username",
    NewPassword "new-password",
    CurrentPassword "current-password",
    OneTimeCode "one-time-code",
    Organization "organization",
    StreetAddress "street-address",
    AddressLine1 "address-line1",
    AddressLine2 "address-line2",
    AddressLine3 "address-line3",
    AddressLevel1 "address-level1",
    AddressLevel2 "address-level2",
    AddressLevel3 "address-level3",
    AddressLevel4 "address-level4",
    Country "country",
    CountryName "country-name",
    PostalCode "postal-code",
    CardName "cc-name",
    CardGivenName "cc-given-name",
    CardAdditionalName "cc-additional-name",
    CardFamilyName "cc-family-name",
    CardNumber "cc-number",
    CardExpiry "cc-exp",
    CardExpiryMonth "cc-exp-month",
    CardExpiryYear "cc-exp-year",
    CardCode "cc-csc",
    CardType "cc-type",
    TransactionCurrency "transaction-currency",
    TransactionAmount "transaction-amount",
    Language "language",
    BirthDate "bday",
    BirthDay "bday-day",
    BirthMonth "bday-month",
    BirthYear "bday-year",
    Sex "sex",
    Url "url",
    Photo "photo",
    Telephone "tel",
    TelephoneCountryCode "tel-country-code",
    TelephoneNational "tel-national",
    TelephoneAreaCode "tel-area-code",
    TelephoneLocal "tel-local",
    TelephoneLocalPrefix "tel-local-prefix",
    TelephoneLocalSuffix "tel-local-suffix",
    TelephoneExtension "tel-extension",
    Email "email",
    InstantMessaging "impp",
}

/// Carries a field's [`FieldPurpose`].
pub const PURPOSE_ATTRIBUTE: &str = "autocomplete";
