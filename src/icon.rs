use crate::config::{ColorRgb, IconStyle};
use crate::protocol::BatteryInfo;
use std::f32::consts::PI;
use tiny_skia::{Pixmap, Transform};

#[cfg(target_os = "linux")]
pub const MULTI_DPI_SIZES: &[u32] = &[24, 32, 48, 64];
#[cfg(target_os = "linux")]
pub const TOOLTIP_ICON_SIZE: u32 = 64;
pub const SWATCH_SIZE: u32 = 18;

fn downsample_premultiplied(src: &Pixmap, factor: u32) -> Pixmap {
    let dst_w = src.width() / factor;
    let dst_h = src.height() / factor;
    let mut dst = Pixmap::new(dst_w, dst_h).expect("valid downsampled icon size");
    let src_w = src.width() as usize;
    let src_data = src.data();
    let dst_data = dst.data_mut();
    let area = (factor * factor) as u32;
    let half = area / 2;
    let f = factor as usize;

    for y in 0..dst_h as usize {
        for x in 0..dst_w as usize {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..f {
                let row = (y * f + sy) * src_w;
                for sx in 0..f {
                    let idx = (row + x * f + sx) * 4;
                    r += src_data[idx] as u32;
                    g += src_data[idx + 1] as u32;
                    b += src_data[idx + 2] as u32;
                    a += src_data[idx + 3] as u32;
                }
            }
            let out_idx = (y * dst_w as usize + x) * 4;
            dst_data[out_idx] = ((r + half) / area) as u8;
            dst_data[out_idx + 1] = ((g + half) / area) as u8;
            dst_data[out_idx + 2] = ((b + half) / area) as u8;
            dst_data[out_idx + 3] = ((a + half) / area) as u8;
        }
    }
    dst
}

fn render_svg_to_pixmap(svg: &str, size: u32) -> Pixmap {
    let ss_factor = if size <= 32 { 4 } else { 1 };
    let render_size = size * ss_factor;
    let mut pixmap = Pixmap::new(render_size, render_size).expect("valid icon size");
    let opt = resvg::usvg::Options::default();
    if let Ok(tree) = resvg::usvg::Tree::from_str(svg, &opt) {
        let tree_size = tree.size();
        let sx = render_size as f32 / tree_size.width();
        let sy = render_size as f32 / tree_size.height();
        let transform = Transform::from_scale(sx, sy);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
    }
    if ss_factor > 1 {
        downsample_premultiplied(&pixmap, ss_factor)
    } else {
        pixmap
    }
}

/// Convert `tiny_skia::Pixmap` (premultiplied RGBA) to unpremultiplied RGBA8888.
#[cfg(any(target_os = "windows", test))]
fn pixmap_to_straight_rgba(pixmap: &Pixmap) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixmap.data().len());
    for px in pixmap.pixels() {
        let c = px.demultiply();
        out.push(c.red());
        out.push(c.green());
        out.push(c.blue());
        out.push(c.alpha());
    }
    out
}

/// Convert `tiny_skia::Pixmap` to ARGB32 big-endian (network byte order) for KDE StatusNotifierItem (`ksni`).
#[cfg(target_os = "linux")]
fn pixmap_to_argb32(pixmap: &Pixmap) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixmap.data().len());
    for px in pixmap.pixels() {
        let c = px.demultiply();
        out.push(c.alpha());
        out.push(c.red());
        out.push(c.green());
        out.push(c.blue());
    }
    out
}

/// Clean geometric SVG `<path>` for numerals 1..9 and status symbols inside a 20x20 local box (0..20).
fn glyph_svg_path(ch: char) -> &'static str {
    match ch {
        '1' => "M 7.2 6.0 L 10.4 3.4 L 10.4 16.6 M 7.0 16.6 L 13.6 16.6",
        '2' => "M 6.0 6.8 C 6.0 4.4 7.8 3.4 10.1 3.4 C 12.5 3.4 14.0 4.8 14.0 6.9 C 14.0 9.1 12.2 10.6 9.5 12.6 L 5.8 16.6 L 14.2 16.6",
        '3' => "M 6.2 5.6 C 7.0 4.1 8.4 3.4 10.1 3.4 C 12.4 3.4 13.9 4.7 13.9 6.6 C 13.9 8.4 12.6 9.6 10.6 9.8 C 12.9 10.0 14.3 11.4 14.3 13.3 C 14.3 15.4 12.5 16.7 10.0 16.7 C 8.0 16.7 6.5 15.9 5.8 14.4",
        '4' => "M 12.6 16.6 L 12.6 3.5 L 5.4 12.7 L 14.8 12.7",
        '5' => "M 13.7 3.6 L 6.7 3.6 L 6.2 9.4 C 7.1 8.7 8.4 8.3 9.9 8.3 C 12.5 8.3 14.2 9.9 14.2 12.4 C 14.2 15.1 12.3 16.7 9.7 16.7 C 7.7 16.7 6.3 15.8 5.6 14.4",
        '6' => "M 13.5 4.9 C 12.7 3.9 11.5 3.4 10.1 3.4 C 7.2 3.4 5.7 6.0 5.7 10.4 C 5.7 14.4 7.4 16.7 10.1 16.7 C 12.6 16.7 14.3 15.0 14.3 12.6 C 14.3 10.3 12.6 8.8 10.2 8.8 C 8.2 8.8 6.7 9.9 6.1 11.5",
        '7' => "M 5.8 3.6 L 14.4 3.6 L 8.6 16.6",
        '8' => "M 10.0 9.6 C 12.2 9.6 13.6 8.3 13.6 6.5 C 13.6 4.7 12.1 3.4 10.0 3.4 C 7.9 3.4 6.4 4.7 6.4 6.5 C 6.4 8.3 7.8 9.6 10.0 9.6 Z M 10.0 9.6 C 12.6 9.6 14.2 11.1 14.2 13.2 C 14.2 15.3 12.4 16.7 10.0 16.7 C 7.6 16.7 5.8 15.3 5.8 13.2 C 5.8 11.1 7.4 9.6 10.0 9.6 Z",
        '9' => "M 6.5 15.1 C 7.3 16.1 8.5 16.6 9.9 16.6 C 12.8 16.6 14.3 14.0 14.3 9.6 C 14.3 5.6 12.6 3.4 9.9 3.4 C 7.4 3.4 5.7 5.0 5.7 7.4 C 5.7 9.7 7.4 11.2 9.8 11.2 C 11.8 11.2 13.3 10.1 13.9 8.5",
        'Z' => "M 6.0 5.2 L 14.0 5.2 L 6.0 14.8 L 14.0 14.8",
        _ => "M 6.5 6.8 C 6.5 4.7 8.1 3.5 10.1 3.5 C 12.2 3.5 13.6 4.8 13.6 6.6 C 13.6 8.4 12.1 9.2 10.8 10.2 C 10.1 10.8 10.0 11.3 10.0 12.3 M 10.0 15.8 L 10.0 16.0",
    }
}

fn battery_ring_color(bat: BatteryInfo) -> &'static str {
    if bat.charging {
        "#38BDF8" // Luminous Sky Cyan when charging
    } else if bat.level <= 20 {
        "#EF4444" // Alert Crimson
    } else if bat.level <= 45 {
        "#F59E0B" // Warm Amber
    } else {
        "#22C55E" // Crisp Emerald
    }
}

fn build_battery_ring_svg(
    battery: Option<BatteryInfo>,
    connected: bool,
    dimmed: bool,
    show_ring: bool,
    compact: bool,
) -> String {
    if !show_ring {
        return String::new();
    }
    let radius = if compact { 27.2f32 } else { 26.8f32 };
    let track_width = if compact { 6.2f32 } else { 4.2f32 };
    let ring_width = if compact { 6.4f32 } else { 4.4f32 };
    let track_opacity = if compact { 0.24f32 } else { 0.13f32 };
    let circumference = 2.0 * PI * radius;

    if !connected {
        let stroke_w = if compact { 5.2f32 } else { 3.6f32 };
        return format!(
            r##"<circle cx="32" cy="32" r="{radius:.2}" fill="none" stroke="#64748B" stroke-width="{stroke_w:.1}" stroke-dasharray="6.0 6.0" opacity="0.72"/>"##
        );
    }

    let track = format!(
        r##"<circle cx="32" cy="32" r="{radius:.2}" fill="none" stroke="#FFFFFF" stroke-width="{track_width:.1}" opacity="{track_opacity:.2}"/>"##
    );

    let Some(bat) = battery else {
        return track;
    };

    let pct = (bat.level.clamp(0, 100) as f32) / 100.0;
    let dash = (circumference * pct).max(if bat.level > 0 { 2.5 } else { 0.0 });
    let gap = (circumference - dash).max(0.0);
    let ring_col = battery_ring_color(bat);
    let ring_opacity = if dimmed { 0.58 } else { 1.0 };

    format!(
        r##"{track}
        <circle cx="32" cy="32" r="{radius:.2}" fill="none"
            stroke="{ring_col}" stroke-width="{ring_width:.1}" stroke-linecap="round"
            stroke-dasharray="{dash:.2} {gap:.2}"
            transform="rotate(-90 32 32)" opacity="{ring_opacity:.2}"/>"##
    )
}

fn build_corner_badge_svg(
    glyph_char: char,
    accent_hex: &str,
    charging: bool,
    dimmed: bool,
    connected: bool,
    compact: bool,
) -> String {
    let badge_bg = "#0A0F1A";
    let badge_ring = if !connected {
        "#94A3B8"
    } else if charging {
        "#38BDF8"
    } else if dimmed {
        "#64748B"
    } else {
        accent_hex
    };

    if compact {
        // Larger, bold high-contrast badge tuned for 16px-24px Windows taskbar icons
        let inner = if charging && connected {
            r##"<path d="M 48.8 35.5 L 40.4 47.2 L 46.2 47.2 L 44.8 56.5 L 53.6 44.4 L 47.8 44.4 Z" fill="#38BDF8"/>"##
                .to_string()
        } else {
            let ch = if !connected {
                '?'
            } else if dimmed {
                'Z'
            } else {
                glyph_char
            };
            let path = glyph_svg_path(ch);
            let stroke_col = if dimmed || !connected {
                "#E2E8F0"
            } else {
                "#FFFFFF"
            };
            format!(
                r##"<g transform="translate(36.0, 36.0) scale(1.05)">
                    <path d="{path}" fill="none" stroke="{stroke_col}" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>
                </g>"##
            )
        };

        return format!(
            r##"<g>
                <circle cx="46.5" cy="46.5" r="16.4" fill="#070B12"/>
                <circle cx="46.5" cy="46.5" r="14.2" fill="{badge_bg}" stroke="{badge_ring}" stroke-width="2.6"/>
                {inner}
            </g>"##
        );
    }

    let inner = if charging && connected {
        // Crisp lightning bolt centered in badge (49, 49)
        r##"<path d="M 50.3 41.3 L 44.2 49.8 L 48.5 49.8 L 47.5 56.7 L 53.8 48.0 L 49.5 48.0 Z" fill="#38BDF8"/>"##
            .to_string()
    } else {
        let ch = if !connected {
            '?'
        } else if dimmed {
            'Z'
        } else {
            glyph_char
        };
        let path = glyph_svg_path(ch);
        let stroke_col = if dimmed || !connected {
            "#CBD5E1"
        } else {
            "#FFFFFF"
        };
        // Scale 20x20 glyph path into 13x13 box centered at (49, 49)
        format!(
            r##"<g transform="translate(42.5, 42.5) scale(0.65)">
                <path d="{path}" fill="none" stroke="{stroke_col}" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"/>
            </g>"##
        )
    };

    format!(
        r##"<g>
            <circle cx="49" cy="49" r="12.5" fill="#090D14"/>
            <circle cx="49" cy="49" r="11.0" fill="{badge_bg}" stroke="{badge_ring}" stroke-width="2.1"/>
            {inner}
        </g>"##
    )
}

pub fn build_tray_svg_for_size(
    style: IconStyle,
    color: ColorRgb,
    glyph_char: char,
    connected: bool,
    dimmed: bool,
    battery: Option<BatteryInfo>,
    show_battery_ring: bool,
    size: u32,
) -> String {
    let compact = size <= 24;
    let effective = if !connected {
        ColorRgb::new(118, 134, 158)
    } else if dimmed {
        color.darken(0.35)
    } else {
        color
    };

    let c_light = effective.lighten(if compact { 0.34 } else { 0.28 }).to_hex();
    let c_mid = effective.to_hex();
    let c_dark = effective.darken(if compact { 0.20 } else { 0.28 }).to_hex();
    let charging = battery.map(|b| b.charging).unwrap_or(false);
    let ring_svg = build_battery_ring_svg(battery, connected, dimmed, show_battery_ring, compact);

    match style {
        IconStyle::MouseRing => {
            let glow_opacity = if !connected {
                0.08
            } else if dimmed {
                0.15
            } else {
                0.30
            };
            let mouse_opacity = if !connected {
                0.62
            } else if dimmed {
                0.80
            } else {
                1.0
            };
            let corner_badge = build_corner_badge_svg(
                glyph_char,
                &c_mid,
                charging,
                dimmed,
                connected,
                compact,
            );

            if compact {
                // Optical small-size MouseRing layout (16px-24px): full-bleed disc, bolder mouse & crisp badge
                return format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#1E2738"/>
      <stop offset="100%" stop-color="#0D121D"/>
    </linearGradient>
    <linearGradient id="mouseFill" x1="0.15" y1="0" x2="0.85" y2="1">
      <stop offset="0%" stop-color="{c_light}"/>
      <stop offset="55%" stop-color="{c_mid}"/>
      <stop offset="100%" stop-color="{c_dark}"/>
    </linearGradient>
  </defs>

  <circle cx="32" cy="32" r="31.2" fill="url(#bg)"/>
  {ring_svg}

  <!-- Bold high-contrast mouse silhouette shifted slightly upper-left for generous badge clearance -->
  <g opacity="{mouse_opacity:.2}" transform="translate(-3.0, -1.5)">
    <path d="M 32 12.0
             C 40.4 12.0 44.5 17.0 44.5 26.2
             C 44.5 33.8 43.8 39.6 42.6 44.0
             C 41.0 49.4 37.0 52.2 32 52.2
             C 27.0 52.2 23.0 49.4 21.4 44.0
             C 20.2 39.6 19.5 33.8 19.5 26.2
             C 19.5 17.0 23.6 12.0 32 12.0 Z"
          fill="url(#mouseFill)"/>
    <rect x="29.6" y="18.0" width="4.8" height="10.2" rx="2.4" fill="#0B101A"/>
    <rect x="30.8" y="19.6" width="2.4" height="7.0" rx="1.2" fill="#FFFFFF" opacity="0.95"/>
  </g>

  {corner_badge}
</svg>"##
                );
            }

            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#1E2636"/>
      <stop offset="100%" stop-color="#0E131E"/>
    </linearGradient>
    <radialGradient id="glow" cx="50%" cy="46%" r="48%">
      <stop offset="0%" stop-color="{c_light}" stop-opacity="{glow_opacity:.2}"/>
      <stop offset="100%" stop-color="{c_mid}" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="mouseFill" x1="0.2" y1="0" x2="0.8" y2="1">
      <stop offset="0%" stop-color="{c_light}"/>
      <stop offset="52%" stop-color="{c_mid}"/>
      <stop offset="100%" stop-color="{c_dark}"/>
    </linearGradient>
  </defs>

  <!-- Base obsidian hardware disc -->
  <circle cx="32" cy="32" r="30.2" fill="url(#bg)" stroke="#090D14" stroke-width="1.6"/>
  <circle cx="32" cy="32" r="29.1" fill="none" stroke="#FFFFFF" stroke-width="0.9" opacity="0.14"/>
  <circle cx="32" cy="32" r="24" fill="url(#glow)"/>

  <!-- Battery progress gauge ring -->
  {ring_svg}

  <!-- Ergonomic ATK A9 wireless mouse silhouette -->
  <g opacity="{mouse_opacity:.2}">
    <!-- Outer body silhouette -->
    <path d="M 32 14.5
             C 39.2 14.5 42.8 18.8 42.8 26.8
             C 42.8 33.4 42.2 38.6 41.2 42.4
             C 39.9 47.2 36.4 49.8 32 49.8
             C 27.6 49.8 24.1 47.2 22.8 42.4
             C 21.8 38.6 21.2 33.4 21.2 26.8
             C 21.2 18.8 24.8 14.5 32 14.5 Z"
          fill="url(#mouseFill)" stroke="#FFFFFF" stroke-opacity="0.24" stroke-width="0.9"/>

    <!-- Button split groove & horizontal click seam -->
    <path d="M 32 15.0 L 32 28.4" stroke="#0C111B" stroke-width="1.5" stroke-opacity="0.72" stroke-linecap="round"/>
    <path d="M 21.8 28.0 Q 32 30.2 42.2 28.0" fill="none" stroke="#0C111B" stroke-width="1.35" stroke-opacity="0.58"/>

    <!-- Scroll wheel pill -->
    <rect x="30.0" y="19.2" width="4.0" height="7.6" rx="2.0" fill="#0B101A" stroke="#FFFFFF" stroke-opacity="0.35" stroke-width="0.7"/>
    <rect x="31.2" y="20.6" width="1.6" height="4.8" rx="0.8" fill="#FFFFFF" opacity="0.88"/>

    <!-- Subtle rear ATK LED accent bar -->
    <path d="M 28.2 43.2 Q 32 44.6 35.8 43.2" fill="none" stroke="#FFFFFF" stroke-width="1.5" stroke-linecap="round" opacity="0.65"/>
  </g>

  <!-- Corner profile / charging badge -->
  {corner_badge}
</svg>"##
            )
        }
        IconStyle::MinimalBadge => {
            let ch = if !connected {
                '?'
            } else if dimmed {
                'Z'
            } else {
                glyph_char
            };
            let path = glyph_svg_path(ch);
            let charging_dot = if charging && connected {
                r##"<path d="M 33.1 44.2 L 28.8 50.1 L 31.8 50.1 L 31.0 55.2 L 35.4 49.0 L 32.4 49.0 Z" fill="#38BDF8"/>"##
            } else {
                ""
            };
            let (bg_r, badge_r, scale, x_off, y_shift, stroke_w) = if compact {
                let y = if charging && connected { 11.5 } else { 14.5 };
                (31.2, 21.6, 1.75, 14.5, y, 3.4)
            } else {
                let y = if charging && connected { 14.0 } else { 17.0 };
                (30.2, 21.4, 1.50, 17.0, y, 2.7)
            };

            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#1E2636"/>
      <stop offset="100%" stop-color="#0E131E"/>
    </linearGradient>
    <linearGradient id="badgeFill" x1="0.15" y1="0" x2="0.85" y2="1">
      <stop offset="0%" stop-color="{c_light}"/>
      <stop offset="55%" stop-color="{c_mid}"/>
      <stop offset="100%" stop-color="{c_dark}"/>
    </linearGradient>
  </defs>

  <circle cx="32" cy="32" r="{bg_r:.1}" fill="url(#bg)"/>
  {ring_svg}
  <circle cx="32" cy="32" r="{badge_r:.1}" fill="url(#badgeFill)"/>

  <!-- Subtle dark drop shadow behind numeral -->
  <g transform="translate({x_off:.1}, {y_shift_shadow:.1}) scale({scale:.2})">
    <path d="{path}" fill="none" stroke="#090D14" stroke-opacity="0.50" stroke-width="{shadow_w:.1}" stroke-linecap="round" stroke-linejoin="round"/>
  </g>
  <!-- Crisp geometric numeral -->
  <g transform="translate({x_off:.1}, {y_shift:.1}) scale({scale:.2})">
    <path d="{path}" fill="none" stroke="#FFFFFF" stroke-width="{stroke_w:.1}" stroke-linecap="round" stroke-linejoin="round"/>
  </g>
  {charging_dot}
</svg>"##,
                y_shift_shadow = y_shift + 1.2,
                shadow_w = stroke_w + 0.4,
            )
        }
    }
}

#[cfg(any(target_os = "windows", test))]
pub fn render_tray_rgba(
    style: IconStyle,
    color: ColorRgb,
    glyph_char: char,
    connected: bool,
    dimmed: bool,
    battery: Option<BatteryInfo>,
    show_battery_ring: bool,
    size: u32,
) -> Vec<u8> {
    let svg = build_tray_svg_for_size(
        style,
        color,
        glyph_char,
        connected,
        dimmed,
        battery,
        show_battery_ring,
        size,
    );
    let pixmap = render_svg_to_pixmap(&svg, size);
    pixmap_to_straight_rgba(&pixmap)
}

#[cfg(target_os = "linux")]
pub fn render_tray_argb32(
    style: IconStyle,
    color: ColorRgb,
    glyph_char: char,
    connected: bool,
    dimmed: bool,
    battery: Option<BatteryInfo>,
    show_battery_ring: bool,
    size: u32,
) -> Vec<u8> {
    let svg = build_tray_svg_for_size(
        style,
        color,
        glyph_char,
        connected,
        dimmed,
        battery,
        show_battery_ring,
        size,
    );
    let pixmap = render_svg_to_pixmap(&svg, size);
    pixmap_to_argb32(&pixmap)
}

pub fn render_tray_png(
    style: IconStyle,
    color: ColorRgb,
    glyph_char: char,
    connected: bool,
    dimmed: bool,
    battery: Option<BatteryInfo>,
    show_battery_ring: bool,
    size: u32,
) -> Result<Vec<u8>, String> {
    let svg = build_tray_svg_for_size(
        style,
        color,
        glyph_char,
        connected,
        dimmed,
        battery,
        show_battery_ring,
        size,
    );
    let pixmap = render_svg_to_pixmap(&svg, size);
    pixmap.encode_png().map_err(|e| format!("PNG encode: {e}"))
}

/// Pack multiple PNG-encoded 32-bit ARGB icon frames into a Windows `.ico` container.
/// Windows Vista+ natively decodes PNG-in-ICO with full 32-bit alpha and zero AND-mask corruption.
#[cfg(any(target_os = "windows", test))]
pub fn encode_ico_from_pngs(entries: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let count = entries.len() as u16;
    let header_size = 6usize + (entries.len() * 16);
    let total_png_bytes: usize = entries.iter().map(|(_, p)| p.len()).sum();
    let mut out = Vec::with_capacity(header_size + total_png_bytes);

    // ICONDIR header
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: 1 = ICO
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = header_size as u32;
    for (size, png) in entries {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim); // bWidth
        out.push(dim); // bHeight
        out.push(0); // bColorCount
        out.push(0); // bReserved
        out.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        out.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        out.extend_from_slice(&(png.len() as u32).to_le_bytes()); // dwBytesInRes
        out.extend_from_slice(&offset.to_le_bytes()); // dwImageOffset
        offset += png.len() as u32;
    }

    for (_, png) in entries {
        out.extend_from_slice(png);
    }
    out
}

#[cfg(any(target_os = "windows", test))]
pub fn render_tray_ico(
    style: IconStyle,
    color: ColorRgb,
    glyph_char: char,
    connected: bool,
    dimmed: bool,
    battery: Option<BatteryInfo>,
    show_battery_ring: bool,
    sizes: &[u32],
) -> Result<Vec<u8>, String> {
    let mut frames = Vec::with_capacity(sizes.len());
    for &sz in sizes {
        let png = render_tray_png(
            style,
            color,
            glyph_char,
            connected,
            dimmed,
            battery,
            show_battery_ring,
            sz,
        )?;
        frames.push((sz, png));
    }
    Ok(encode_ico_from_pngs(&frames))
}

fn build_swatch_svg(color: ColorRgb, selected: bool) -> String {
    let light = color.lighten(0.24).to_hex();
    let mid = color.to_hex();
    let dark = color.darken(0.24).to_hex();
    let ring = if selected {
        r##"<circle cx="12" cy="12" r="10.2" fill="none" stroke="#FFFFFF" stroke-width="1.8" opacity="0.95"/>"##
    } else {
        r##"<circle cx="12" cy="12" r="9.8" fill="none" stroke="#0B0F19" stroke-width="1.2" opacity="0.55"/>"##
    };
    let dot = if selected {
        r##"<circle cx="12" cy="12" r="3.1" fill="#FFFFFF" opacity="0.95"/>"##
    } else {
        ""
    };

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">
  <defs>
    <linearGradient id="sw" x1="0.2" y1="0" x2="0.8" y2="1">
      <stop offset="0%" stop-color="{light}"/>
      <stop offset="55%" stop-color="{mid}"/>
      <stop offset="100%" stop-color="{dark}"/>
    </linearGradient>
  </defs>
  <circle cx="12" cy="12" r="8.8" fill="url(#sw)"/>
  {ring}
  {dot}
</svg>"##
    )
}

#[cfg(target_os = "linux")]
pub fn render_color_swatch_png(color: ColorRgb, selected: bool) -> Vec<u8> {
    let svg = build_swatch_svg(color, selected);
    let pixmap = render_svg_to_pixmap(&svg, SWATCH_SIZE);
    pixmap.encode_png().unwrap_or_default()
}

#[cfg(target_os = "windows")]
pub fn render_color_swatch_rgba(color: ColorRgb, selected: bool) -> Vec<u8> {
    let svg = build_swatch_svg(color, selected);
    let pixmap = render_svg_to_pixmap(&svg, SWATCH_SIZE);
    pixmap_to_straight_rgba(&pixmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_exact_buffer_size() {
        let rgba = render_tray_rgba(
            IconStyle::MouseRing,
            ColorRgb::new(59, 130, 246),
            '1',
            true,
            false,
            Some(BatteryInfo {
                level: 82,
                charging: false,
                voltage_mv: 4050,
            }),
            true,
            64,
        );
        assert_eq!(rgba.len(), 64 * 64 * 4);
    }

    #[test]
    fn renders_minimal_badge_png() {
        let png = render_tray_png(
            IconStyle::MinimalBadge,
            ColorRgb::new(239, 68, 68),
            '2',
            true,
            false,
            Some(BatteryInfo {
                level: 45,
                charging: true,
                voltage_mv: 3920,
            }),
            true,
            64,
        )
        .unwrap();
        assert!(png.starts_with(b"\x89PNG"));
    }

    #[test]
    fn renders_valid_multi_size_ico() {
        let ico = render_tray_ico(
            IconStyle::MouseRing,
            ColorRgb::new(59, 130, 246),
            '1',
            true,
            false,
            Some(BatteryInfo {
                level: 85,
                charging: false,
                voltage_mv: 4235,
            }),
            true,
            &[16, 24, 32],
        )
        .unwrap();
        // ICONDIR: reserved=0, type=1, count=3
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 3, 0]);
        // First entry is 16x16 and its PNG payload starts with PNG magic
        assert_eq!(ico[6], 16);
        assert_eq!(ico[7], 16);
        let first_offset = u32::from_le_bytes([ico[18], ico[19], ico[20], ico[21]]) as usize;
        assert!(ico[first_offset..].starts_with(b"\x89PNG"));
    }
}
