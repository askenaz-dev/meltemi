// SPDX-License-Identifier: Apache-2.0

//! The versions the updater compares: `MAJOR.MINOR.PATCH`, with an optional
//! prerelease that orders before its release (actualizar-desde-el-cliente
//! design D1).
//!
//! Small on purpose. Every piece Meltemi publishes — the IDE's stamped patch
//! releases, the Diagrams CLI on npm — uses three numbers; anything richer
//! would be a comparison nobody here needs.

use std::cmp::Ordering;
use std::fmt;

/// A published or installed version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    /// `1.2.3-rc.1` → `rc.1`. A version without one is the release itself.
    pre: Option<String>,
}

impl Version {
    /// Reads `1.2.3`, `v1.2.3`, `1.2.3-rc.1` or `1.2.3+build`. Anything else —
    /// fewer than three numbers, a word — is `None`: an unreadable version is
    /// reported as such, never guessed.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        // Build metadata never orders (SemVer §10).
        let text = text.split('+').next().unwrap_or(text);
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) if !pre.is_empty() => (core, Some(pre.to_string())),
            Some(_) => return None,
            None => (text, None),
        };
        let mut numbers = core.split('.');
        let mut next = || -> Option<u64> {
            let part = numbers.next()?;
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        };
        let (major, minor, patch) = (next()?, next()?, next()?);
        if numbers.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    /// The version this program was built as: the release stamp in a published
    /// binary, the source's declared version in a local build.
    #[must_use]
    pub fn of_this_build() -> Option<Self> {
        Self::parse(env!("CARGO_PKG_VERSION"))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        Ok(())
    }
}

impl serde::Serialize for Version {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Version {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("not a version: {text}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|| panic!("{text} should parse"))
    }

    #[test]
    fn reads_the_shapes_meltemi_publishes() {
        assert_eq!(v("0.2.38").to_string(), "0.2.38");
        assert_eq!(v("v0.2.38").to_string(), "0.2.38");
        assert_eq!(v(" 1.11.50\n").to_string(), "1.11.50");
        assert_eq!(v("1.2.3-rc.1").to_string(), "1.2.3-rc.1");
        assert_eq!(v("1.2.3+abc").to_string(), "1.2.3");
    }

    #[test]
    fn an_unreadable_version_is_none_not_a_guess() {
        for bad in ["", "0.2", "0.2.x", "1.2.3.4", "latest", "1.2.3-", "-1.2.3"] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn orders_by_number_not_by_text() {
        assert!(v("0.2.38") > v("0.2.9"));
        assert!(v("0.10.0") > v("0.9.99"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert_eq!(v("v0.2.38"), v("0.2.38"));
    }

    #[test]
    fn a_prerelease_orders_before_its_release() {
        assert!(v("1.2.3-rc.1") < v("1.2.3"));
        assert!(v("1.2.3-rc.1") > v("1.2.2"));
        assert!(v("1.2.3-alpha") < v("1.2.3-beta"));
    }

    #[test]
    fn this_build_has_a_version() {
        assert!(Version::of_this_build().is_some());
    }
}
