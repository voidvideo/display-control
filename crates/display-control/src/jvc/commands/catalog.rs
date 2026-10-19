use super::{Catalog, Choice, CommandDescriptor, Encoding};
fn choices(text: &'static str) -> Encoding {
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
    if catalog == Catalog::Unknown {
        return out;
    }
    add("contrast", "PMCN", true, true, Encoding::Signed16);
    add("brightness", "PMBR", true, true, Encoding::Signed16);
    add("color", "PMCO", true, true, Encoding::Signed16);
    add("tint", "PMTI", true, true, Encoding::Signed16);
    add("gain_red", "PMGR", true, true, Encoding::Signed16);
    add("gain_green", "PMGG", true, true, Encoding::Signed16);
    add("gain_blue", "PMGB", true, true, Encoding::Signed16);
    add("offset_red", "PMOR", true, true, Encoding::Signed16);
    add("offset_green", "PMOG", true, true, Encoding::Signed16);
    add("offset_blue", "PMOB", true, true, Encoding::Signed16);
    add("picture_tone_white", "PMFW", true, true, Encoding::Signed16);
    add("picture_tone_red", "PMFR", true, true, Encoding::Signed16);
    add("picture_tone_green", "PMFG", true, true, Encoding::Signed16);
    add("picture_tone_blue", "PMFB", true, true, Encoding::Signed16);
    add("bright_level_white", "PMRW", true, true, Encoding::Signed16);
    add("bright_level_red", "PMRR", true, true, Encoding::Signed16);
    add("bright_level_green", "PMRG", true, true, Encoding::Signed16);
    add("bright_level_blue", "PMRB", true, true, Encoding::Signed16);
    add("dark_level_white", "PMKW", true, true, Encoding::Signed16);
    add("dark_level_red", "PMKR", true, true, Encoding::Signed16);
    add("dark_level_green", "PMKG", true, true, Encoding::Signed16);
    add("dark_level_blue", "PMKB", true, true, Encoding::Signed16);
    add("mask_left", "ISML", true, true, Encoding::Signed16);
    add("mask_right", "ISMR", true, true, Encoding::Signed16);
    add("mask_top", "ISMT", true, true, Encoding::Signed16);
    add("mask_bottom", "ISMB", true, true, Encoding::Signed16);
    add("lens_aperture", "PMLA", true, true, Encoding::Signed16);
    add("enhance", "PMEN", true, true, Encoding::Signed16);
    add("hue_red", "PMHR", true, true, Encoding::Signed16);
    add("hue_yellow", "PMHY", true, true, Encoding::Signed16);
    add("hue_green", "PMHG", true, true, Encoding::Signed16);
    add("hue_cyan", "PMHC", true, true, Encoding::Signed16);
    add("hue_blue", "PMHB", true, true, Encoding::Signed16);
    add("hue_magenta", "PMHM", true, true, Encoding::Signed16);
    add("saturation_red", "PMSR", true, true, Encoding::Signed16);
    add("saturation_yellow", "PMSY", true, true, Encoding::Signed16);
    add("saturation_green", "PMSG", true, true, Encoding::Signed16);
    add("saturation_cyan", "PMSC", true, true, Encoding::Signed16);
    add("saturation_blue", "PMSB", true, true, Encoding::Signed16);
    add("saturation_magenta", "PMSM", true, true, Encoding::Signed16);
    add(
        "color_brightness_red",
        "PMLR",
        true,
        true,
        Encoding::Signed16,
    );
    add(
        "color_brightness_yellow",
        "PMLY",
        true,
        true,
        Encoding::Signed16,
    );
    add(
        "color_brightness_green",
        "PMLG",
        true,
        true,
        Encoding::Signed16,
    );
    add(
        "color_brightness_cyan",
        "PMLC",
        true,
        true,
        Encoding::Signed16,
    );
    add(
        "color_brightness_blue",
        "PMLB",
        true,
        true,
        Encoding::Signed16,
    );
    add(
        "color_brightness_magenta",
        "PMLM",
        true,
        true,
        Encoding::Signed16,
    );
    add(
        "hdmi_range",
        "ISIL",
        true,
        true,
        choices("limited=0 full=1 super_white=2 auto=3"),
    );
    add(
        "hdmi_color_space",
        "ISHS",
        true,
        true,
        choices("auto=0 ycbcr444=1 ycbcr422=2 rgb=3"),
    );
    add("lens_lock", "INLL", true, true, choices("off=0 on=1"));
    add("lens_pattern", "INIP", true, true, choices("off=0 on=1"));
    add(
        "installation_style",
        "INIS",
        true,
        true,
        choices("front=0 ceiling_front=1 rear=2 ceiling_rear=3"),
    );
    add(
        "color_management",
        "PMCB",
        true,
        true,
        choices("off=0 on=1"),
    );
    add("screen_adjust", "INSC", true, true, choices("off=0 on=1"));
    add("panel_alignment", "INPA", true, true, choices("off=0 on=1"));
    add("eco_mode", "FUEM", true, true, choices("off=0 on=1"));
    add("control4", "FUCF", true, true, choices("off=0 on=1"));
    add("high_altitude", "INHA", true, true, choices("off=0 on=1"));
    add("background", "DSBC", true, true, choices("blue=0 black=1"));
    add(
        "menu_position",
        "DSMP",
        true,
        true,
        choices("top_left=0 top_right=1 center=2 bottom_left=3 bottom_right=4"),
    );
    add("source_display", "DSSD", true, true, choices("off=0 on=1"));
    add("logo", "DSLO", true, true, choices("off=0 on=1"));
    add(
        "off_timer",
        "FUOT",
        true,
        true,
        choices("off=0 one_hour=1 two_hours=2 three_hours=3 four_hours=4"),
    );
    add("focus_near", "INFN", true, true, choices("stop=0 start=1"));
    add("focus_far", "INFF", true, true, choices("stop=0 start=1"));
    add("zoom_tele", "INZT", true, true, choices("stop=0 start=1"));
    add("zoom_wide", "INZW", true, true, choices("stop=0 start=1"));
    add("shift_left", "INSL", true, true, choices("stop=0 start=1"));
    add("shift_right", "INSR", true, true, choices("stop=0 start=1"));
    add("shift_up", "INSU", true, true, choices("stop=0 start=1"));
    add("shift_down", "INSD", true, true, choices("stop=0 start=1"));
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
            add(
                "installation_memory_save",
                "INMS",
                false,
                true,
                choices("1=0 2=1 3=2 4=3 5=4 6=5 7=6 8=7 9=8 10=9"),
            );
        }
        Catalog::Commands2024 | Catalog::Commands2025 => {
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
            add(
                "installation_memory_save",
                "INMS",
                false,
                true,
                choices(memory),
            );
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
