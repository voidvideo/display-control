use super::{Catalog, Choice, CommandDescriptor, Encoding};
pub(super) fn choices(text: &'static str) -> Encoding {
    Encoding::Choice {
        choices: text
            .split_whitespace()
            .filter_map(|pair| pair.split_once('='))
            .map(|(id, wire)| Choice { id, wire })
            .collect(),
    }
}
pub(super) fn commands(catalog: Catalog, identity: &str) -> Vec<CommandDescriptor> {
    let mut out = Vec::new();
    let mut add = |id, code, readable, writable, encoding| {
        out.push(CommandDescriptor {
            id,
            code,
            readable,
            writable,
            encoding,
            catalog,
        })
    };
    add("input", "IP", true, true, choices("hdmi_1=6 hdmi_2=7"));
    add(
        "signal_present",
        "SC",
        true,
        false,
        choices("absent=0 present=1"),
    );
    super::common::add(&mut add);
    if catalog == Catalog::Unknown {
        // Shared wire values are usable without claiming device support or
        // assigning this identity to another generation's catalog.
        add(
            "picture_mode",
            "PMPM",
            true,
            true,
            choices(
                "cinema=01 natural=03 user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11",
            ),
        );
        return out;
    }
    super::tone::add(catalog, identity, &mut add);
    match catalog {
        Catalog::Commands2015 => {
            let modes = if identity == "ILAFPJ -- XHP3" {
                "film=00 cinema=01 animation=02 natural=03 thx=06 user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11"
            } else {
                "cinema=01 animation=02 natural=03 user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11"
            };
            add("picture_mode", "PMPM", true, true, choices(modes));
            add(
                "mask",
                "ISMA",
                true,
                true,
                choices("custom_1=0 custom_2=1 off=2 custom_3=3"),
            );
            add(
                "aspect",
                "ISAS",
                true,
                true,
                choices("4_3=0 16_9=1 zoom=2 auto=3 just=4 full=5"),
            );
            add("color_temperature", "PMCL", true, true, choices("5500k=0 6500k=2 7500k=4 9300k=8 high_bright=9 custom_1=A custom_2=B custom_3=C xenon_1=D xenon_2=E xenon_3=F"));
            add(
                "gamma",
                "PMGT",
                true,
                true,
                choices(
                    "normal=0 a=1 b=2 c=3 custom_1=4 custom_2=5 custom_3=6 d=7 film_1=A film_2=B",
                ),
            );
            add("lamp_power", "PMLP", true, true, choices("normal=0 high=1"));
            add(
                "clear_motion_drive",
                "PMCM",
                true,
                true,
                choices("off=0 low=3 high=4 inverse_telecine=5"),
            );
            add(
                "intelligent_aperture",
                "PMDI",
                true,
                true,
                choices("off=0 auto_1=1 auto_2=2"),
            );
            add(
                "clear_black",
                "PMAN",
                true,
                true,
                choices("off=0 low=1 high=2"),
            );
            let memory = if identity == "ILAFPJ -- XHP3" {
                "1=0 2=1 3=2 4=3 5=4 6=5 7=6 8=7 9=8 10=9"
            } else {
                "1=0 2=1 3=2 4=3 5=4"
            };
            add("lens_memory_load", "INML", false, true, choices(memory));
            add("lens_memory_save", "INMS", false, true, choices(memory));
            let profiles = if identity == "ILAFPJ -- XHP3" {
                "off=00 film_1=01 film_2=02 standard=03 cinema_1=04 cinema_2=05 anime_1=06 anime_2=07 video=08 xv_color=09 cinema_3d=0C thx=0D custom_1=0E custom_2=0F custom_3=10 custom_4=11 custom_5=12 film_3=13 video_3d=14 animation_3d=15 film_3d=1E thx_3d=20 reference=21 custom_6=22"
            } else {
                "off=00 standard=03 cinema_1=04 anime_1=06 video=08 cinema_3d=0C custom_1=0E custom_2=0F custom_3=10 custom_4=11 custom_5=12 video_3d=14 animation_3d=15 custom_6=22"
            };
            add("color_profile", "PMPR", true, true, choices(profiles));
        }
        Catalog::Commands2018 => {
            let profiles = if matches!(identity, "ILAFPJ -- A2B1" | "ILAFPJ -- B2A1") {
                "off=00 film_1=01 film_2=02 bt709=03 cinema=04 anime=06 video=08 hdr=0A bt2020=0B thx=0D custom_1=0E custom_2=0F custom_3=10 custom_4=11 custom_5=12 dci=21 custom_6=22"
            } else if matches!(identity, "ILAFPJ -- A2B2" | "ILAFPJ -- B2A2") {
                "off=00 film_1=01 film_2=02 bt709=03 cinema=04 anime=06 video=08 hdr=0A bt2020=0B custom_1=0E custom_2=0F custom_3=10 custom_4=11 custom_5=12 dci=21 custom_6=22"
            } else {
                "off=00 bt709=03 cinema=04 video=08 hdr=0A custom_1=0E custom_2=0F custom_3=10 custom_4=11 custom_5=12 dci=21 custom_6=22"
            };
            add("color_profile", "PMPR", true, true, choices(profiles));

            let modes = if identity.ends_with('1') {
                "film=00 cinema=01 natural=03 hdr10=04 thx=06 user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11 hlg=14"
            } else if identity.ends_with('2') {
                "film=00 cinema=01 natural=03 hdr10=04 user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11 hlg=14"
            } else {
                "cinema=01 natural=03 hdr10=04 user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11 hlg=14"
            };
            add("picture_mode", "PMPM", true, true, choices(modes));
            add("mask", "ISMA", true, true, choices("on=1 off=2"));
            add(
                "aspect",
                "ISAS",
                true,
                true,
                choices("zoom=2 auto=3 native=4"),
            );
            add(
                "intelligent_aperture",
                "PMDI",
                true,
                true,
                choices("off=0 auto_1=1 auto_2=2"),
            );
            add("lamp_power", "PMLP", true, true, choices("normal=0 high=1"));
            add(
                "installation_memory_load",
                "INML",
                false,
                true,
                choices("1=0 2=1 3=2 4=3 5=4 6=5 7=6 8=7 9=8 10=9"),
            );
        }
        Catalog::Commands2021 => {
            let wide = matches!(identity, "ILAFPJ -- B5A1" | "ILAFPJ -- B5A2");
            let modes = if wide {
                "film=00 cinema=01 natural=03 hdr10=04 frame_adapt_hdr=0B user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11 hlg=14 hdr10_plus=15 pana_pq=16"
            } else {
                "cinema=01 natural=03 hdr10=04 frame_adapt_hdr=0B user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11 hlg=14 hdr10_plus=15 pana_pq=16"
            };
            add("picture_mode", "PMPM", true, true, choices(modes));
            let profiles = if wide {
                "off_normal=00 film_1=01 film_2=02 bt709=03 cinema=04 anime=06 video=08 bt2020_wide=0B custom_1=0E custom_2=0F custom_3=10 custom_4=11 custom_5=12 dci=21 custom_6=22 bt2020_normal=24 off_wide=25 auto=26"
            } else {
                "off_normal=00 bt709=03 cinema=04 video=08 custom_1=0E custom_2=0F custom_3=10 custom_4=11 custom_5=12 dci=21 custom_6=22 bt2020_normal=24 auto=26"
            };
            add("color_profile", "PMPR", true, true, choices(profiles));
            add("mask", "ISMA", true, true, choices("on=1 off=2"));
            add(
                "aspect",
                "ISAS",
                true,
                true,
                choices("zoom=2 auto=3 native=4"),
            );
            add(
                "anamorphic",
                "INVS",
                true,
                true,
                choices("off=0 a=1 b=2 c=3 d=4"),
            );
            add(
                "installation_memory_load",
                "INML",
                false,
                true,
                choices("1=0 2=1 3=2 4=3 5=4 6=5 7=6 8=7 9=8 10=9"),
            );
            add("low_latency", "PMLL", true, true, choices("off=0 on=1"));
            add(
                "clear_motion_drive",
                "PMCM",
                true,
                true,
                choices("off=0 low=3 high=4 inverse_telecine=5"),
            );
            add(
                "motion_enhance",
                "PMME",
                true,
                true,
                choices("off=0 low=1 high=2"),
            );
            add(
                "hdr_level",
                "PMHL",
                true,
                true,
                choices("auto=0 minus_2=1 minus_1=2 zero=3 plus_1=4 plus_2=5"),
            );
            add(
                "hdr10_picture_mode",
                "ISHD",
                true,
                true,
                choices(
                    "hdr10=1 user_4=5 user_5=6 user_6=7 frame_adapt_hdr=8 pana_pq=9 last_setting=F",
                ),
            );
            add(
                "hlg_picture_mode",
                "ISHL",
                true,
                true,
                choices("hlg=1 user_4=5 user_5=6 user_6=7 last_setting=F"),
            );
            if identity == "ILAFPJ -- B5B1" {
                add("lamp_power", "PMLP", true, true, choices("low=0 high=1"));
                add(
                    "intelligent_aperture",
                    "PMDI",
                    true,
                    true,
                    choices("off=0 auto_1=1 auto_2=2"),
                );
            } else {
                add(
                    "laser_power",
                    "PMLP",
                    true,
                    true,
                    choices("low=0 high=1 mid=2"),
                );
                add(
                    "dynamic_control",
                    "PMDC",
                    true,
                    true,
                    choices("off=0 mode_1=1 mode_2=2"),
                );
                add("eshift", "PMUS", true, true, choices("off=0 on=1"));
            }
        }
        Catalog::Commands2024 | Catalog::Commands2025 => {
            add(
                "dynamic_control",
                "PMDC",
                true,
                true,
                choices("off=0 low=1 high=2 balanced=3"),
            );
            add("laser_current", "PMCV", true, true, Encoding::Signed16);
            add("max_cll", "IFMC", true, false, Encoding::Signed16);
            add("max_fall", "IFMF", true, false, Encoding::Signed16);
            if catalog == Catalog::Commands2024 {
                add("max_dml", "IFMD", true, false, Encoding::Signed16);
            }

            let modes = if catalog == Catalog::Commands2024 {
                "cinema=01 natural=03 frame_adapt_hdr=0B sdr_1=0C sdr_2=0D hdr_1=0E hdr_2=0F hlg=14 hdr10_plus=15 filmmaker=17 frame_adapt_hdr_2=18 vivid=1B"
            } else {
                "film=00 cinema=01 natural=03 hdr10=04 frame_adapt_hdr=0B user_1=0C user_2=0D user_3=0E user_4=0F user_5=10 user_6=11 hlg=14 hdr10_plus=15 filmmaker=17 frame_adapt_hdr_2=18 frame_adapt_hdr_3_or_hdr_vivid=19 vivid=1B natural_low_latency=1C hdr10_low_latency=1D hlg_low_latency=1E"
            };
            add("picture_mode", "PMPM", true, true, choices(modes));
            add("mask", "ISMA", true, true, choices("on=1 off=2"));
            add(
                "aspect",
                "ISAS",
                true,
                true,
                choices("zoom=2 auto=3 native=4"),
            );
            add(
                "anamorphic",
                "INVS",
                true,
                true,
                choices("off=0 a=1 b=2 c=3 d=4"),
            );
            add(
                "hdr_signal",
                "IFHR",
                true,
                false,
                choices("sdr=0 hdr=1 pq=2 hlg=3 hdr10_plus=4 none=F"),
            );
            add(
                "content_type",
                "PMCT",
                true,
                true,
                choices("auto=0 sdr=1 hdr10_plus=2 hdr10=3 hlg=4"),
            );
            add("deep_black", "PMBK", true, true, choices("off=0 on=1"));
            let memory = if catalog == Catalog::Commands2024 {
                "1=0 2=1 3=2 4=3 5=4"
            } else {
                "1=0 2=1 3=2 4=3 5=4 6=5 7=6 8=7 9=8 10=9"
            };
            add(
                "installation_memory_load",
                "INML",
                false,
                true,
                choices(memory),
            );
            if catalog == Catalog::Commands2024 {
                add(
                    "installation_memory_save",
                    "INMS",
                    false,
                    true,
                    choices(memory),
                );
            }
            let profiles = if identity == "ILAFPJ -- D8A2" {
                "off_normal=00 bt709=03 cinema=04 video=08 custom_1=0E custom_2=0F custom_3=10 custom_4=11 dci=21 vivid=23 bt2020_normal=24 auto=26"
            } else {
                "off_normal=00 bt709=03 cinema=04 anime=06 video=08 bt2020_wide=0B custom_1=0E custom_2=0F custom_3=10 custom_4=11 dci=21 vivid=23 bt2020_normal=24 off_wide=25 auto=26"
            };
            add("color_profile", "PMPR", true, true, choices(profiles));
        }
        Catalog::Unknown => {}
    }
    out
}
