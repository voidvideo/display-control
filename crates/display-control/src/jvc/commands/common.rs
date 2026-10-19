use super::{catalog::choices, Encoding};
pub(super) fn add(add: &mut dyn FnMut(&'static str, &'static str, bool, bool, Encoding)) {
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
    add(
        "pixel_horizontal_red",
        "INXR",
        true,
        true,
        Encoding::Signed16,
    );
    add(
        "pixel_horizontal_blue",
        "INXB",
        true,
        true,
        Encoding::Signed16,
    );
    add("pixel_vertical_red", "INYR", true, true, Encoding::Signed16);
    add(
        "pixel_vertical_blue",
        "INYB",
        true,
        true,
        Encoding::Signed16,
    );
    add("keystone_vertical", "INKV", true, true, Encoding::Signed16);
    add(
        "screen_adjust_number",
        "INSA",
        true,
        true,
        Encoding::Signed16,
    );
    add(
        "horizontal_resolution",
        "IFRH",
        true,
        false,
        Encoding::Signed16,
    );
    add(
        "vertical_resolution",
        "IFRV",
        true,
        false,
        Encoding::Signed16,
    );
    add(
        "horizontal_frequency_x100",
        "IFFH",
        true,
        false,
        Encoding::Signed16,
    );
    add(
        "vertical_frequency_x100",
        "IFFV",
        true,
        false,
        Encoding::Signed16,
    );
    add(
        "light_source_hours",
        "IFLT",
        true,
        false,
        Encoding::Signed16,
    );
}
