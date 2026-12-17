use std::fmt;
use std::str::FromStr;

use laravel::config::Section;
use laravel::time::tz::TimeZone;

/// Settings for how the public site presents itself.
#[derive(Debug, Clone, Section)]
pub struct Site {
    /// The zone a published moment is shown in, so an evening article shows its own day.
    #[env("SITE_TIMEZONE")]
    pub time_zone: SiteTimeZone,
}

/// An IANA time zone name, such as `Europe/London`, that browsers and the server both know.
///
/// Unset, it is the computer's own zone, or UTC when that zone can't be read or has no IANA name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteTimeZone(String);

impl SiteTimeZone {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.0
    }
}

impl Default for SiteTimeZone {
    fn default() -> Self {
        let system = TimeZone::try_system()
            .ok()
            .and_then(|zone| zone.iana_name().map(str::to_owned));

        if let Some(name) = system {
            Self(name)
        } else {
            tracing::info!("the computer's time zone has no IANA name, so the site uses UTC");
            Self("UTC".to_owned())
        }
    }
}

impl FromStr for SiteTimeZone {
    type Err = UnknownTimeZone;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let name = name.trim();
        // Only names a browser's `Intl` accepts too, which rules out POSIX strings like `EST5EDT,M3.2.0,M11.1.0`.
        match TimeZone::get(name) {
            Ok(zone) if zone.iana_name().is_some() => Ok(Self(name.to_owned())),
            _ => Err(UnknownTimeZone(name.to_owned())),
        }
    }
}

impl fmt::Display for SiteTimeZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownTimeZone(String);

impl fmt::Display for UnknownTimeZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "\"{}\" is not a known time zone (use an IANA name such as Europe/London)",
            self.0
        )
    }
}

impl std::error::Error for UnknownTimeZone {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_name_is_kept_as_given() -> Result<(), UnknownTimeZone> {
        assert_eq!("America/New_York".parse::<SiteTimeZone>()?.name(), "America/New_York");
        assert_eq!("UTC".parse::<SiteTimeZone>()?.name(), "UTC");

        Ok(())
    }

    #[test]
    fn an_unknown_name_is_refused_with_its_name() {
        let error = "Mars/Base".parse::<SiteTimeZone>().err().map(|error| error.to_string());

        assert_eq!(
            error.as_deref(),
            Some("\"Mars/Base\" is not a known time zone (use an IANA name such as Europe/London)")
        );
    }

    #[test]
    fn without_a_setting_the_zone_is_a_known_iana_name() {
        let zone = SiteTimeZone::default();

        assert_ne!(zone.name(), "");
        assert!(TimeZone::get(zone.name()).is_ok());
    }
}
