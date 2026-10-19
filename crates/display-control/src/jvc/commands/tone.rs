//! Tone controls with explicit parameter widths from catalog tables and reference encoders.
use super::{catalog::choices, Catalog, Encoding};
pub(super) fn add(
    catalog: Catalog,
    identity: &str,
    add: &mut dyn FnMut(&'static str, &'static str, bool, bool, Encoding),
) {
    match catalog {
        Catalog::Commands2015 | Catalog::Unknown => {}
        Catalog::Commands2018
        | Catalog::Commands2021
        | Catalog::Commands2024
        | Catalog::Commands2025 => {
            let wide = matches!(
                identity,
                "ILAFPJ -- A2B1"
                    | "ILAFPJ -- A2B2"
                    | "ILAFPJ -- B2A1"
                    | "ILAFPJ -- B2A2"
                    | "ILAFPJ -- B5A1"
                    | "ILAFPJ -- B5A2"
                    | "ILAFPJ -- D8A1"
                    | "ILAFPJ -- B8A1"
                    | "ILAFPJ -- B8A2"
            );
            let mut temp = choices("5500k=00 6500k=02 7500k=04 9300k=08 high_bright=09 custom_1=0A custom_2=0B hdr10=0C hlg=14");
            if let Encoding::Choice { choices: values } = &mut temp {
                if matches!(
                    identity,
                    "ILAFPJ -- B5A3" | "ILAFPJ -- A2B3" | "ILAFPJ -- B2A3"
                ) {
                    values.retain(|v| v.id != "custom_1");
                }
                if wide {
                    values.extend(unpack("xenon_1=0D xenon_2=0E"));
                }
                if catalog != Catalog::Commands2018 {
                    values.extend(unpack("hdr10_plus=15"));
                }
            }
            add("color_temperature", "PMCL", true, true, temp);
            let mut correction = choices("5500k=00 6500k=02 7500k=04 9300k=08 high_bright=09");
            if wide {
                if let Encoding::Choice { choices: values } = &mut correction {
                    values.extend(unpack("xenon_1=0D xenon_2=0E"));
                }
            }
            add(
                "color_temperature_correction",
                "PMCC",
                true,
                true,
                correction,
            );
            let mut gamma = unpack("2_2=00 cinema_1=01 cinema_2=02 custom_1=04 custom_2=05 custom_3=06 hdr_hlg=07 2_4=08 2_6=09 hdr_pq=0C");
            if wide && catalog != Catalog::Commands2024 || catalog == Catalog::Commands2018 {
                gamma.extend(unpack("film_1=0A film_2=0B"));
            }
            match catalog {
                Catalog::Commands2018 => {
                    if matches!(identity, "ILAFPJ -- A2B1" | "ILAFPJ -- B2A1") {
                        gamma.extend(unpack("thx=10"));
                    }
                }
                Catalog::Commands2021 => {
                    gamma.extend(unpack("pana_pq=0D"));
                    if identity != "ILAFPJ -- B5B1" {
                        gamma.extend(unpack("hdr_auto=15"));
                    }
                }
                Catalog::Commands2024 | Catalog::Commands2025 => {
                    gamma.extend(unpack("hdr_auto=15 vivid=16"))
                }
                Catalog::Commands2015 | Catalog::Unknown => {}
            }
            add(
                "gamma",
                "PMGT",
                true,
                true,
                Encoding::Choice { choices: gamma },
            );
        }
    }
}
fn unpack(text: &'static str) -> Vec<super::Choice> {
    match choices(text) {
        Encoding::Choice { choices } => choices,
        Encoding::Signed16 => unreachable!(),
    }
}
