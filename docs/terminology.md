# Projector control terminology

Status: proposed vocabulary; source inspection, not implemented or hardware-tested
support. Research date: 2026-10-19. See the [library proposal](design.md)
for the API, discovery, runtime, Python, and distribution design.

<!-- Page brief: Library and driver authors need to translate vendor controls into
consistent public semantics. This reference maps names and records the limits of
each mapping. Outcome: choose a common operation or retain a vendor operation
without losing meaning. Excludes runtime implementation and transport recipes.
Evidence: pinned source files and vendor protocol guides below.
Outline: canonical meanings; eight-brand mapping; ambiguous names; descriptor
requirements; evidence gaps. Each section supports the translation decision. -->

## Proposed canonical meanings

These are semantic names, not a commitment to implement every method immediately.
Keep them consistent across Rust, Python, and executable requests. A shared name
does not imply every model supports the operation or the same choice values.

| Semantic name | Meaning and boundary |
| --- | --- |
| `power_state` / `set_power` | Reported state versus requested on/standby. Preserve warming, cooling, and errors where available. Reachability is separate. |
| `input` / `select_input` | A discrete physical or logical input. Opening a source menu is a remote-key operation. |
| `signal_status` | Reported incoming signal attributes, such as HDR or encoding. Read-only telemetry, separate from processing overrides. |
| `picture_mode` | Select a vendor picture preset. Values remain driver/profile-qualified. |
| `gamut_profile` | Select a color-gamut/profile setting. Does not mean RGB versus YCbCr encoding or a physical filter command. |
| `input_encoding` | Configure interpretation of input encoding, such as RGB or YCbCr, where exposed. |
| `input_range` | Configure input quantization range. Preserve per-input scope and vendor choices. |
| `input_transfer` | Override interpretation of the signal transfer function. Separate from reported HDR status. |
| `gamma_curve` | Select a vendor curve; preserve its identity. A numeric `gamma_exponent` is a separate capability. |
| `tone_mapping` | Vendor processing controls with explicit parameters; no universal HDR-strength scale. |
| `light_source_mode` / `light_source_level` | Discrete lamp/laser mode versus adjustable level. Publish native units/ranges; do not invent a common percentage. |
| `image_brightness` | Image-processing brightness adjustment, separate from illumination power. |
| `aspect_mode` | Image scaling/anamorphic treatment, separate from lens position or screen masking. |
| `lens_memory` | Recall stored lens settings when that scope is established. Broader installation/profile recalls remain separate. |
| `digital_mask` | Projector image masking. Does not operate an external motorized screen. |
| `video_blank`, `av_mute`, `optical_shutter` | Separate operations: suppress image, suppress audio/video, or operate an optical shutter. |
| `remote_key` | Send a remote-control action. Toggles and menu navigation retain that meaning. |

## Initial brand mapping

“Candidate” means the naming aligns, but model/firmware support and exact effects
still need profile evidence. Command identifiers below are not complete wire
packets; each protocol also has framing and session requirements.

| Brand / inspected family | Vendor term and command evidence | Proposed mapping and boundary |
| --- | --- | --- |
| JVC D-ILA | Picture Mode `PMPM`; Color Profile `PMPR`; HDMI Input Level `ISIL`; HDMI Color Space `ISHS`; Installation Mode `INML`. [JVC source][jvc] | `picture_mode`, candidate `gamut_profile`, `input_range`, `input_encoding`. Keep installation recall vendor-specific until its affected settings are recorded per family. |
| Sony SDCP | Calibration Preset `0x0002`; Color Space `0x003B`; HDMI 1/2 Dynamic Range `0x006E` / `0x006F`; Picture Position `0x0066`. [Sony source][sony] | `picture_mode`, candidate `gamut_profile`, per-input `input_range`. Picture Position is a candidate `lens_memory`; establish recalled settings per model. ADCP has its own command encoding. |
| Epson ESC/VP | Color Mode `CMODE?` / `CMODE {code}` in the [integration][epson-code]; `PWR`, `SOURCE`, `MUTE` in the [vendor guide][epson-guide]. | Color Mode maps to `picture_mode`; power and discrete source selection map to common operations. Determine whether MUTE suppresses audio as well as video per model. The cited home-projector guide does not document CMODE. |
| BenQ W5800 | Picture Mode `appmod`; Lamp Mode `lampm`; custom light output `lampcustom`; Brightness `bri`; Aspect Ratio `asp`; Blank `blank`; Projector Position `pp`. [Vendor guide][benq], printed pp. 7–10. | `picture_mode`, `light_source_mode`, candidate `light_source_level`, `image_brightness`, `aspect_mode`, `video_blank`. Projector Position describes mounting orientation, not lens memory. |
| XGIMI integration-supported models | `power` sends `KEYPRESSES:116`; power-off sends `KEYPRESSES:30`; `choose_source` sends `KEYPRESSES:2102`. [Source][xgimi] | Preserve remote-key semantics. The power key is not discrete power-on; choose-source is not `select_input(id)`. No discrete picture-mode command verified in this pass. |
| Valerion VisionMaster | [AWOL Link entry point][valerion] and [linked command sheet][valerion-sheet]; initial retrieval established UDP port 4352 but did not expose command rows. | Mapping pending. Do not infer picture-mode, input, or power semantics from another brand or transport alone. |
| Christie Companion-supported families | Power `PWR`, Channel `CHA`, Shutter `SHU` in the [integration][christie]. Vendor catalogs differ across M/Mirage/Jazz/cinema families; see the main proposal. | Power is a common-operation candidate. Keep Channel as a vendor recall operation until its scope is established; do not equate it to a physical input. Keep shutter separate from electronic blanking. Picture-preset mapping remains family-specific research. |
| Barco Pulse | `profile.activateprofile`; `profile.createprofile` takes a list of domains. [Method catalog][barco-methods]. `image.gamma`, `image.gammatype`, `optics.shutter.target` and `.position` in the [property catalog][barco-properties]. | Profiles can recall multiple domains, so retain `device_profile` semantics. Separate numeric gamma from transfer interpretation. Shutter target is requested state; position is observed state. |

## Names that must not be merged

| Similar labels | Normalization rule |
| --- | --- |
| Epson Color Mode / JVC Color Profile / Sony Color Space | Epson's preset belongs under `picture_mode`. Gamut/profile selection is separate. JVC's HDMI Color Space belongs under input encoding. |
| Sony Picture Position / BenQ Projector Position | Preserve lens-related recall versus mounting orientation. Similar labels do not establish shared semantics. |
| Picture preset / installation mode / Christie channel / Barco profile | Only map to `picture_mode` when the recall scope is a picture preset. Record broader affected domains explicitly. |
| HDR detected / HDR override / HDR processing | Reported signal, input interpretation, and tone mapping are three different kinds of operation. |
| Gamma preset / numeric gamma | A named curve is not a floating-point exponent. Keep parameter types separate. |
| Brightness / lamp mode / laser level | Processing adjustment, discrete illumination mode, and illumination level need distinct descriptors. |
| Blank / mute / shutter | Do not claim equivalent physical or audio effects. Expose actual behavior and supported state queries. |
| Power key / power target / network presence | Toggle, discrete request, and reachability are distinct. None establishes a confirmed power state by itself. |

## What a mapped operation must retain

Extend the proposal's operation descriptors with the information needed to make
these mappings reviewable:

- Stable semantic ID where equivalence is established, plus a driver-qualified
  operation ID and original vendor label.
- Native command/property identifier, protocol family, and applicable model and
  firmware profile.
- Parameter types, native units and ranges, allowed choice IDs, and scope such as
  HDMI input number or affected recall domains.
- Separate set/query availability and completion evidence: sent, acknowledged,
  or confirmed. A command response is not automatically state confirmation.
- Provenance: vendor document/revision, inspected source revision, and any
  hardware-tested model/firmware record. Unsupported and unknown remain distinct.

Keep native mode names visible to users. “Cinema” and “Reference” remain choices
within a device's catalog; do not silently translate one brand's mode into
another brand's similarly named mode. Rust typed methods, Python methods, and
dynamic execution should resolve to the same descriptor and driver behavior.

## Coverage and remaining evidence

All eight requested brands have a research entry; they do **not** yet have equal
command coverage. This pass establishes concrete terminology from six inspected
codebases and the BenQ protocol guide. Valerion's command rows remain unverified.
XGIMI evidence is predominantly remote actions. Christie needs family-specific
picture/recall mappings. Legacy Barco and older serial models need their own
catalogs rather than inheriting modern network-driver claims.

The next research pass should fill model/firmware profiles, allowed values,
query responses, and recall scope. No hardware validation or implemented support
is claimed by this map. Licensing and suitability for code reuse are separate
from using these sources to understand terminology.

[jvc]: https://github.com/iloveicedgreentea/pyjvcprojector/blob/a484707413a5f240c725d3cd5e9ed2772594075d/jvcprojector/const.py
[sony]: https://github.com/apaperclip/sony_projector_protocol/blob/7ecc868fd56d98f4a3c6a397f3a77ddc8da89997/src/sony_projector_protocol/sdcp.py
[epson-code]: https://github.com/mase1981/uc-intg-epson/blob/ce9d80465f04207a7c3e1b5a662c79a483023ccd/uc_intg_epson/escvpnet.py
[epson-guide]: https://files.support.epson.com/pdf/pltw1_/pltw1_cm.pdf
[benq]: https://esupportdownload.benq.com/esupport/PROJECTOR%20FOR%20CONSUMER/Control%20Protocols/W5800/W5800_RS232%20Control%20Guide_1.0.1_Windows_250409141831.pdf
[xgimi]: https://github.com/manymuch/Xgimi-4-Home-Assistant/blob/d63da2d638ac45f9c11ff38220a889009fd2d9c4/custom_components/xgimi/pyxgimi.py
[valerion]: https://support.valerion.com/hc/en-us/articles/17088458288143-What-is-AWOL-Link
[valerion-sheet]: https://docs.google.com/spreadsheets/d/1HawY81mBVMd1gWJ_ILrx36kF0Edu8lhr/edit
[christie]: https://github.com/bitfocus/companion-module-christie-projector/blob/b456ba72de93d6ff5fa8d6721b8223aa1ded528e/src/actions.js
[barco-methods]: https://github.com/efstratios97/barco-pulse-rs/blob/9463a9906556f34fc2d4c69ee3144dea6cdca43a/src/barco_api/methods.json
[barco-properties]: https://github.com/efstratios97/barco-pulse-rs/blob/9463a9906556f34fc2d4c69ee3144dea6cdca43a/src/barco_api/properties.json
