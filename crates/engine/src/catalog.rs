use optimizer_shared::{OptimizationCategory, Profile, Risk};

use crate::store::{Target, Value};

/// Operating system of a definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Windows 10 and 11.
    Windows,
    /// Linux.
    Linux,
}

impl Platform {
    /// System this program was built for.
    pub const CURRENT: Self = if cfg!(windows) {
        Self::Windows
    } else {
        Self::Linux
    };
}

#[derive(Debug, Clone, Copy)]
enum Setting {
    /// Key, name and number.
    Registry(&'static str, &'static str, u32),
    PowerPlan(&'static str),
    /// Schema, key and value.
    GSettings(&'static str, &'static str, &'static str),
}

/// Static description of an optimization.
#[derive(Debug)]
pub struct Definition {
    /// Stable identifier.
    pub id: &'static str,
    /// System it belongs to.
    pub platform: Platform,
    /// Group.
    pub category: OptimizationCategory,
    /// Side effects.
    pub risk: Risk,
    /// Vendor documentation.
    pub references: &'static [&'static str],
    settings: &'static [Setting],
}

impl Definition {
    /// Settings and the values they get.
    pub fn desired(&self) -> Vec<(Target, Value)> {
        self.settings
            .iter()
            .map(|setting| match *setting {
                Setting::Registry(key, name, number) => (
                    Target::Registry {
                        key: key.to_owned(),
                        name: name.to_owned(),
                    },
                    Value::Integer(number),
                ),
                Setting::PowerPlan(plan) => (Target::PowerPlan, Value::Text(plan.to_owned())),
                Setting::GSettings(schema, key, value) => (
                    Target::GSettings {
                        schema: schema.to_owned(),
                        key: key.to_owned(),
                    },
                    Value::Text(value.to_owned()),
                ),
            })
            .collect()
    }
}

use OptimizationCategory::{Battery, Gaming, Performance, Privacy};
use Platform::{Linux, Windows};

/// Every optimization, for every system.
///
/// All of them are preferences of the current user that the system itself lets
/// the user change. None needs administrator rights.
pub static DEFINITIONS: &[Definition] = &[
    Definition {
        id: "game_recording_off",
        platform: Windows,
        category: Gaming,
        risk: Risk::Low,
        references: &[
            "https://learn.microsoft.com/windows/client-management/mdm/policy-csp-applicationmanagement#allowgamedvr",
        ],
        settings: &[Setting::Registry(
            r"System\GameConfigStore",
            "GameDVR_Enabled",
            0,
        )],
    },
    Definition {
        id: "game_mode_on",
        platform: Windows,
        category: Gaming,
        risk: Risk::Low,
        references: &[
            "https://support.xbox.com/en-US/help/games-apps/game-setup-and-play/use-game-mode-gaming-on-pc",
        ],
        settings: &[Setting::Registry(
            r"Software\Microsoft\GameBar",
            "AutoGameModeEnabled",
            1,
        )],
    },
    Definition {
        id: "high_performance_power",
        platform: Windows,
        category: Performance,
        risk: Risk::Medium,
        references: &[
            "https://learn.microsoft.com/windows/win32/power/power-policy-settings",
            "https://learn.microsoft.com/windows/win32/api/powersetting/nf-powersetting-powersetactivescheme",
        ],
        settings: &[Setting::PowerPlan("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")],
    },
    Definition {
        id: "power_saver",
        platform: Windows,
        category: Battery,
        risk: Risk::Medium,
        references: &["https://learn.microsoft.com/windows/win32/power/power-policy-settings"],
        settings: &[Setting::PowerPlan("a1841308-3541-4fab-bc81-f71556f20b4a")],
    },
    Definition {
        id: "transparency_off",
        platform: Windows,
        category: Performance,
        risk: Risk::Low,
        references: &["https://learn.microsoft.com/windows/apps/design/style/acrylic"],
        settings: &[Setting::Registry(
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "EnableTransparency",
            0,
        )],
    },
    Definition {
        id: "advertising_id_off",
        platform: Windows,
        category: Privacy,
        risk: Risk::Low,
        references: &[
            "https://learn.microsoft.com/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services#181-general",
        ],
        settings: &[Setting::Registry(
            r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
            "Enabled",
            0,
        )],
    },
    Definition {
        id: "app_launch_tracking_off",
        platform: Windows,
        category: Privacy,
        risk: Risk::Low,
        references: &[
            "https://learn.microsoft.com/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services#181-general",
        ],
        settings: &[Setting::Registry(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            "Start_TrackProgs",
            0,
        )],
    },
    Definition {
        id: "tailored_experiences_off",
        platform: Windows,
        category: Privacy,
        risk: Risk::Low,
        references: &[
            "https://learn.microsoft.com/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services",
        ],
        settings: &[Setting::Registry(
            r"Software\Microsoft\Windows\CurrentVersion\Privacy",
            "TailoredExperiencesWithDiagnosticDataEnabled",
            0,
        )],
    },
    Definition {
        id: "high_performance_power",
        platform: Linux,
        category: Performance,
        risk: Risk::Medium,
        references: &["https://gitlab.freedesktop.org/upower/power-profiles-daemon"],
        settings: &[Setting::PowerPlan("performance")],
    },
    Definition {
        id: "power_saver",
        platform: Linux,
        category: Battery,
        risk: Risk::Medium,
        references: &["https://gitlab.freedesktop.org/upower/power-profiles-daemon"],
        settings: &[Setting::PowerPlan("power-saver")],
    },
    Definition {
        id: "gnome_animations_off",
        platform: Linux,
        category: Performance,
        risk: Risk::Low,
        references: &["https://gitlab.gnome.org/GNOME/gsettings-desktop-schemas"],
        settings: &[Setting::GSettings(
            "org.gnome.desktop.interface",
            "enable-animations",
            "false",
        )],
    },
    Definition {
        id: "gnome_usage_stats_off",
        platform: Linux,
        category: Privacy,
        risk: Risk::Low,
        references: &["https://gitlab.gnome.org/GNOME/gsettings-desktop-schemas"],
        settings: &[Setting::GSettings(
            "org.gnome.desktop.privacy",
            "send-software-usage-stats",
            "false",
        )],
    },
];

const PROFILES: &[(&str, &[&str])] = &[
    (
        "gaming",
        &[
            "game_mode_on",
            "game_recording_off",
            "high_performance_power",
        ],
    ),
    (
        "performance",
        &[
            "high_performance_power",
            "transparency_off",
            "gnome_animations_off",
        ],
    ),
    (
        "battery",
        &["power_saver", "transparency_off", "gnome_animations_off"],
    ),
    (
        "privacy",
        &[
            "advertising_id_off",
            "app_launch_tracking_off",
            "tailored_experiences_off",
            "gnome_usage_stats_off",
        ],
    ),
];

/// Optimizations of one system.
pub fn definitions(platform: Platform) -> impl Iterator<Item = &'static Definition> {
    DEFINITIONS
        .iter()
        .filter(move |definition| definition.platform == platform)
}

/// Built-in profiles with the optimizations of one system.
pub fn profiles(platform: Platform) -> Vec<Profile> {
    PROFILES
        .iter()
        .map(|(id, members)| Profile {
            id: (*id).to_owned(),
            optimizations: members
                .iter()
                .filter(|member| definitions(platform).any(|item| item.id == **member))
                .map(|member| (*member).to_owned())
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn identifiers_are_unique_and_documented() {
        for platform in [Windows, Linux] {
            let mut seen = HashSet::new();
            for definition in definitions(platform) {
                assert!(seen.insert(definition.id), "{}", definition.id);
                assert!(!definition.references.is_empty());
                assert!(!definition.desired().is_empty());
            }
        }
    }

    #[test]
    fn profiles_name_real_optimizations_without_conflicts() {
        for (_, members) in PROFILES {
            for member in *members {
                assert!(
                    DEFINITIONS.iter().any(|item| item.id == *member),
                    "{member}"
                );
            }
        }
        for platform in [Windows, Linux] {
            for profile in profiles(platform) {
                assert!(!profile.optimizations.is_empty(), "{}", profile.id);
                let mut targets = HashSet::new();
                for definition in definitions(platform)
                    .filter(|item| profile.optimizations.iter().any(|id| id == item.id))
                {
                    for (target, _) in definition.desired() {
                        assert!(targets.insert(target), "{}", profile.id);
                    }
                }
            }
        }
    }
}
