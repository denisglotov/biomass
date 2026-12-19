use crate::game::grid::{navigate_edge, CellType, Edge, EdgeState};
use crate::game::state::{GamePhase, GameState, SoundTrigger};
use macroquad::prelude::*;

use super::fx::{
    CloneFxParams, Confetti, Particle, Shockwave, Snowflake, SplashBead, WetDropletJump, WetSplash,
};

// Festive New Year palette (Midnight Navy + Champagne Gold + Frost/Silver)
const MIDNIGHT_BG: Color = Color::from_rgba(11, 17, 36, 255);
const MIDNIGHT_PANEL: Color = Color::from_rgba(20, 29, 56, 255);
const MIDNIGHT_PANEL_DARK: Color = Color::from_rgba(14, 21, 44, 255);
const MIDNIGHT_DIVIDER: Color = Color::from_rgba(72, 86, 128, 255);
const CHAMPAGNE_GOLD: Color = Color::from_rgba(255, 212, 102, 255);
const CHAMPAGNE_SOFT: Color = Color::from_rgba(255, 232, 168, 220);
const FROST_WHITE: Color = Color::from_rgba(235, 245, 255, 255);
const FROST_LINE: Color = Color::from_rgba(148, 197, 235, 130);
const ICE_CYAN: Color = Color::from_rgba(125, 232, 255, 255);
const FESTIVE_EMERALD: Color = Color::from_rgba(16, 224, 132, 255);
const FESTIVE_RUBY: Color = Color::from_rgba(255, 77, 109, 255);
const SNOW_TARGET_COUNT: usize = 56;

const CONFETTI_COLORS: [Color; 7] = [
    Color::from_rgba(255, 212, 102, 255), // Champagne Gold
    Color::from_rgba(255, 184, 48, 255),  // Radiant Gold
    Color::from_rgba(226, 232, 240, 255), // Metallic Silver
    Color::from_rgba(125, 232, 255, 255), // Ice Blue
    Color::from_rgba(255, 77, 109, 255),  // Ruby Red
    Color::from_rgba(16, 224, 132, 255),  // Pine Emerald
    Color::from_rgba(255, 255, 255, 255), // Snow White
];

const FAIRY_LIGHT_COLORS: [Color; 4] = [
    Color::from_rgba(255, 212, 102, 255), // Warm Gold
    Color::from_rgba(255, 77, 109, 255),  // Ruby
    Color::from_rgba(16, 224, 132, 255),  // Emerald
    Color::from_rgba(125, 232, 255, 255), // Ice Blue
];

const FIREWORK_COLORS: [Color; 4] = [
    Color::from_rgba(255, 215, 100, 255), // Champagne Gold
    Color::from_rgba(255, 245, 220, 255), // Warm Silver-White
    Color::from_rgba(255, 77, 109, 255),  // Ruby
    Color::from_rgba(125, 232, 255, 255), // Ice Blue
];

const SPLASH_COLORS: [Color; 5] = [
    Color::from_rgba(0, 230, 118, 255),
    Color::from_rgba(105, 240, 174, 255),
    Color::from_rgba(174, 234, 0, 255),
    Color::from_rgba(209, 250, 229, 255),
    Color::from_rgba(255, 255, 255, 255),
];

fn draw_sparkle(cx: f32, cy: f32, radius: f32, color: Color) {
    let inner = radius * 0.24;
    let thickness = (radius * 0.18).max(1.0);
    // Horizontal and vertical rays
    draw_line(cx - radius, cy, cx + radius, cy, thickness, color);
    draw_line(cx, cy - radius, cx, cy + radius, thickness, color);
    // Soft diamond core
    let top = vec2(cx, cy - inner * 1.4);
    let right = vec2(cx + inner * 1.4, cy);
    let bottom = vec2(cx, cy + inner * 1.4);
    let left = vec2(cx - inner * 1.4, cy);
    draw_triangle(top, right, bottom, color);
    draw_triangle(top, bottom, left, color);
}

fn draw_flanking_sparkles(left_x: f32, right_x: f32, y: f32, scale: f32, tw: f32, color: Color) {
    draw_sparkle(left_x, y, (5.0 + 3.0 * tw) * scale, color);
    draw_sparkle(right_x, y, (5.0 + 3.0 * (1.0 - tw)) * scale, color);
}

fn draw_fairy_light_strip(x1: f32, y1: f32, x2: f32, y2: f32, count: usize, t: f32, scale: f32) {
    if count < 2 {
        return;
    }
    for i in 0..count {
        let u = i as f32 / (count - 1) as f32;
        let x = x1 + (x2 - x1) * u;
        let y = y1 + (y2 - y1) * u;
        let base = FAIRY_LIGHT_COLORS[i % FAIRY_LIGHT_COLORS.len()];
        let twinkle = ((t * 2.8 + i as f32 * 1.37).sin() * 0.5 + 0.5).powf(1.4);
        let bulb_r = (2.1 + 0.8 * twinkle) * scale;

        // Soft glowing halo
        draw_circle(
            x,
            y,
            bulb_r * (2.2 + 0.8 * twinkle),
            Color::new(base.r, base.g, base.b, 0.12 + 0.22 * twinkle),
        );
        // Bulb body
        draw_circle(
            x,
            y,
            bulb_r,
            Color::new(base.r, base.g, base.b, 0.55 + 0.45 * twinkle),
        );
        // Crisp bright filament glint
        draw_circle(
            x,
            y,
            bulb_r * 0.45,
            Color::new(1.0, 1.0, 1.0, 0.45 + 0.55 * twinkle),
        );
    }
}

fn draw_empty_tile(cx: f32, cy: f32, cell_size: f32, r: usize, c: usize) {
    let tile_color = if (r + c).is_multiple_of(2) {
        Color::from_rgba(241, 247, 255, 255)
    } else {
        Color::from_rgba(219, 231, 246, 255)
    };

    draw_rectangle(
        cx + 1.0,
        cy + 1.0,
        cell_size - 2.0,
        cell_size - 2.0,
        tile_color,
    );

    draw_rectangle_lines(
        cx + 1.0,
        cy + 1.0,
        cell_size - 2.0,
        cell_size - 2.0,
        1.0,
        FROST_LINE,
    );
}

fn edge_midpoint(edge: Edge, gx: f32, gy: f32, cell_size: f32) -> (f32, f32) {
    let (mx, my) = edge.midpoint();
    (gx + mx * cell_size, gy + my * cell_size)
}

fn draw_wall_barricade(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    is_in_construction: bool,
    t: f32,
    scale: f32,
) {
    if is_in_construction {
        let shine_phase = (t * 7.5).sin() * 0.5 + 0.5;
        let main_alpha = (60.0 + 195.0 * shine_phase) as u8;
        let aura_alpha = (10.0 + 200.0 * shine_phase) as u8;
        let aura_w = (8.0 + 8.0 * shine_phase) * scale;

        // Outer shining hazard aura
        draw_line(
            x1,
            y1,
            x2,
            y2,
            aura_w,
            Color::from_rgba(255, 180, 0, aura_alpha),
        );
        // Main hazard yellow line (shines on and off)
        draw_line(
            x1,
            y1,
            x2,
            y2,
            6.0 * scale,
            Color::from_rgba(255, (170.0 + 70.0 * shine_phase) as u8, 0, main_alpha),
        );
        // Neon yellow-white core
        draw_line(
            x1,
            y1,
            x2,
            y2,
            2.0 * scale,
            Color::from_rgba(255, 255, (160.0 + 95.0 * shine_phase) as u8, main_alpha),
        );

        let node_r = (4.0 + 2.0 * shine_phase) * scale;
        draw_circle(x1, y1, node_r, Color::from_rgba(255, 200, 64, main_alpha));
        draw_circle(
            x1,
            y1,
            node_r * 0.5,
            Color::from_rgba(255, 252, 225, main_alpha),
        );
        draw_circle(x2, y2, node_r, Color::from_rgba(255, 200, 64, main_alpha));
        draw_circle(
            x2,
            y2,
            node_r * 0.5,
            Color::from_rgba(255, 252, 225, main_alpha),
        );
        // Subtle champagne sparkle glints on active nodes
        let glint_color = Color::from_rgba(255, 248, 210, (110.0 + 130.0 * shine_phase) as u8);
        draw_sparkle(x1, y1, (4.5 + 2.5 * shine_phase) * scale, glint_color);
        draw_sparkle(x2, y2, (4.5 + 2.5 * shine_phase) * scale, glint_color);
    } else {
        let frost_pulse = (t * 2.2 + x1 * 0.03 + y1 * 0.03).sin() * 0.5 + 0.5;
        draw_line(
            x1,
            y1,
            x2,
            y2,
            10.0 * scale,
            Color::from_rgba(125, 232, 255, 85),
        );
        draw_line(
            x1,
            y1,
            x2,
            y2,
            5.0 * scale,
            Color::from_rgba(72, 202, 235, 255),
        );
        draw_line(x1, y1, x2, y2, 2.0 * scale, FROST_WHITE);

        draw_circle(x1, y1, 5.0 * scale, ICE_CYAN);
        draw_circle(x1, y1, 2.2 * scale, WHITE);
        draw_circle(x2, y2, 5.0 * scale, ICE_CYAN);
        draw_circle(x2, y2, 2.2 * scale, WHITE);
        if frost_pulse > 0.72 {
            let glint_alpha = (((frost_pulse - 0.72) / 0.28) * 200.0) as u8;
            draw_sparkle(
                x1,
                y1,
                6.0 * scale,
                Color::from_rgba(240, 250, 255, glint_alpha),
            );
        }
    }
}

fn star_rating_str(star_rating: usize) -> &'static str {
    match star_rating {
        3 => "⭐ ⭐ ⭐",
        2 => "⭐ ⭐ ☆",
        _ => "⭐ ☆ ☆",
    }
}

pub struct Hud {
    pub font: Option<Font>,
    pub stone_textures: [Texture2D; 3],
    pub hovered_edge: Option<Edge>,
    pub suppressed_hover_edge: Option<Edge>,
    pub selected_edge: Option<Edge>,
    pub tv_mode: bool,
    pub is_paused: bool,
    pub pause_selected_button: usize,
    pub modal_selected_button: usize,
    pub last_mouse_pos: (f32, f32),
    pub particles: Vec<Particle>,
    pub confetti: Vec<Confetti>,
    pub snowflakes: Vec<Snowflake>,
    pub shockwaves: Vec<Shockwave>,
    pub wet_jumps: Vec<WetDropletJump>,
    pub wet_splashes: Vec<WetSplash>,
    pub pan_offset: (f32, f32),
    pub drag_start: Option<(f32, f32)>,
    pub is_dragging: bool,
    pub last_level_idx: usize,
    pub celebration_spawned: bool,
    pub render_target: Option<RenderTarget>,
}

impl Hud {
    pub fn new() -> Self {
        let font = {
            let font_bytes = include_bytes!("../../assets/fonts/Symbola-Subset.ttf");
            load_ttf_font_from_bytes(font_bytes).ok()
        };

        let stone_textures = [
            Texture2D::from_file_with_format(
                include_bytes!("../../assets/stones/stone1.png"),
                Some(ImageFormat::Png),
            ),
            Texture2D::from_file_with_format(
                include_bytes!("../../assets/stones/stone2.png"),
                Some(ImageFormat::Png),
            ),
            Texture2D::from_file_with_format(
                include_bytes!("../../assets/stones/stone3.png"),
                Some(ImageFormat::Png),
            ),
        ];

        for tex in &stone_textures {
            tex.set_filter(FilterMode::Linear);
        }

        #[cfg(target_os = "android")]
        let tv_mode = crate::android::is_tv_device();
        #[cfg(not(target_os = "android"))]
        let tv_mode = false;

        Self {
            font,
            stone_textures,
            hovered_edge: None,
            suppressed_hover_edge: None,
            selected_edge: None,
            tv_mode,
            is_paused: false,
            pause_selected_button: 0,
            modal_selected_button: 1,
            last_mouse_pos: (0.0, 0.0),
            particles: Vec::new(),
            confetti: Vec::new(),
            snowflakes: Vec::new(),
            shockwaves: Vec::new(),
            wet_jumps: Vec::new(),
            wet_splashes: Vec::new(),
            pan_offset: (0.0, 0.0),
            drag_start: None,
            is_dragging: false,
            last_level_idx: 0,
            celebration_spawned: false,
            render_target: None,
        }
    }

    pub fn draw_text_str(&self, text: &str, x: f32, y: f32, font_size: f32, color: Color) {
        if let Some(ref font) = self.font {
            draw_text_ex(
                text,
                x,
                y,
                TextParams {
                    font: Some(font),
                    font_size: font_size as u16,
                    color,
                    ..Default::default()
                },
            );
        } else {
            draw_text(text, x, y, font_size, color);
        }
    }

    pub fn measure_text_str(&self, text: &str, font_size: f32) -> TextDimensions {
        measure_text(text, self.font.as_ref(), font_size as u16, 1.0)
    }

    fn draw_centered_fitted_text(
        &self,
        text: &str,
        center_x: f32,
        y: f32,
        max_w: f32,
        font_size: f32,
        color: Color,
    ) {
        let mut size = font_size;
        let mut dim = self.measure_text_str(text, size);
        if dim.width > max_w && dim.width > 0.0 {
            size *= max_w / dim.width;
            dim = self.measure_text_str(text, size);
        }
        self.draw_text_str(text, center_x - dim.width / 2.0, y, size, color);
    }

    pub fn spawn_burst(&mut self, x: f32, y: f32, color: Color, count: usize, sparkle: bool) {
        for _ in 0..count {
            let angle = rand::gen_range(0.0, std::f32::consts::TAU);
            let speed = rand::gen_range(40.0, 145.0);
            let life = rand::gen_range(0.4, 0.85);
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                radius: rand::gen_range(3.0, 6.0),
                color,
                life,
                max_life: life,
                sparkle,
            });
        }
    }

    pub fn spawn_firework(&mut self, cx: f32, cy: f32, cell_size: f32) {
        self.spawn_shockwave(cx, cy, CHAMPAGNE_GOLD, cell_size * 1.45);
        self.spawn_shockwave(cx, cy, ICE_CYAN, cell_size * 1.0);
        for (idx, &color) in FIREWORK_COLORS.iter().enumerate() {
            let is_sparkle = idx < 2;
            self.spawn_burst(cx, cy, color, 14, is_sparkle);
        }
    }

    fn ensure_snowfall(&mut self, screen_w: f32, screen_h: f32) {
        while self.snowflakes.len() < SNOW_TARGET_COUNT {
            let is_gold = rand::gen_range(0.0, 1.0) < 0.24;
            self.snowflakes.push(Snowflake {
                x: rand::gen_range(0.0, screen_w.max(1.0)),
                y: rand::gen_range(0.0, screen_h.max(1.0)),
                speed_y: rand::gen_range(16.0, 44.0),
                sway_amp: rand::gen_range(10.0, 28.0),
                sway_freq: rand::gen_range(0.7, 1.7),
                sway_phase: rand::gen_range(0.0, std::f32::consts::TAU),
                radius: if is_gold {
                    rand::gen_range(1.6, 3.4)
                } else {
                    rand::gen_range(1.4, 3.0)
                },
                alpha: if is_gold {
                    rand::gen_range(0.35, 0.72)
                } else {
                    rand::gen_range(0.22, 0.60)
                },
                is_gold,
            });
        }
    }

    fn draw_snowfall(&self, offset_x: f32, offset_y: f32, scale: f32, t: f32) {
        for flake in &self.snowflakes {
            let x = flake.x + offset_x;
            let y = flake.y + offset_y;
            let r = flake.radius * scale;
            if flake.is_gold {
                let twinkle = (t * 2.6 + flake.sway_phase).sin() * 0.5 + 0.5;
                let a = flake.alpha * (0.45 + 0.55 * twinkle);
                let col = Color::new(CHAMPAGNE_GOLD.r, CHAMPAGNE_GOLD.g, CHAMPAGNE_GOLD.b, a);
                draw_sparkle(x, y, r * 1.45, col);
            } else {
                let col = Color::new(FROST_WHITE.r, FROST_WHITE.g, FROST_WHITE.b, flake.alpha);
                draw_circle(x, y, r, col);
            }
        }
    }

    pub fn spawn_shockwave(&mut self, cx: f32, cy: f32, color: Color, max_radius: f32) {
        self.shockwaves.push(Shockwave {
            cx,
            cy,
            radius: 5.0,
            max_radius,
            color,
            alpha: 1.0,
        });
    }

    pub fn spawn_clone_fx(&mut self, params: CloneFxParams) {
        let seed = rand::gen_range(0.0, 100.0);
        self.wet_jumps.push(WetDropletJump {
            from_r: params.from_r,
            from_c: params.from_c,
            to_r: params.to_r,
            to_c: params.to_c,
            from_x: params.from_x,
            from_y: params.from_y,
            to_x: params.to_x,
            to_y: params.to_y,
            life: 0.45,
            max_life: 0.45,
            cell_size: params.cell_size,
            seed,
            has_splashed: false,
        });

        // Parent cell mitosis ripple recoil
        self.spawn_shockwave(
            params.from_x,
            params.from_y,
            Color::from_rgba(0, 230, 118, 180),
            params.cell_size * 0.75,
        );
    }

    pub fn spawn_wet_splash(&mut self, cx: f32, cy: f32, cell_size: f32) {
        let mut beads = Vec::new();

        for _ in 0..16 {
            let angle = rand::gen_range(0.0, std::f32::consts::TAU);
            let speed = rand::gen_range(35.0, 135.0);
            let vx = angle.cos() * speed;
            let vy = angle.sin() * speed - rand::gen_range(20.0, 50.0);
            let life = rand::gen_range(0.24, 0.40);
            let color = SPLASH_COLORS[rand::gen_range(0, SPLASH_COLORS.len())];

            beads.push(SplashBead {
                x: cx + angle.cos() * rand::gen_range(1.0, 6.0),
                y: cy + angle.sin() * rand::gen_range(1.0, 6.0),
                vx,
                vy,
                radius: rand::gen_range(2.0, 4.2),
                color,
                life,
                max_life: life,
            });
        }

        self.wet_splashes.push(WetSplash {
            cx,
            cy,
            cell_size,
            life: 0.40,
            max_life: 0.40,
            beads,
        });

        // Wet impact shockwaves
        self.spawn_shockwave(cx, cy, Color::from_rgba(0, 230, 118, 220), cell_size * 1.2);
        self.spawn_shockwave(
            cx,
            cy,
            Color::from_rgba(105, 240, 174, 240),
            cell_size * 0.8,
        );
        self.spawn_shockwave(
            cx,
            cy,
            Color::from_rgba(255, 255, 255, 230),
            cell_size * 0.45,
        );
    }

    pub fn spawn_confetti_burst(&mut self, cx: f32, cy: f32, count: usize, scale: f32) {
        for _ in 0..count {
            let angle = rand::gen_range(-std::f32::consts::PI * 0.95, -std::f32::consts::PI * 0.05);
            let speed = rand::gen_range(160.0, 480.0) * scale;
            let life = rand::gen_range(2.8, 5.2);
            let color = CONFETTI_COLORS[rand::gen_range(0, CONFETTI_COLORS.len())];
            self.confetti.push(Confetti {
                x: cx,
                y: cy,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                rotation: rand::gen_range(0.0, std::f32::consts::TAU),
                rotation_speed: rand::gen_range(-8.0, 8.0),
                width: rand::gen_range(9.0, 16.0) * scale,
                height: rand::gen_range(5.0, 10.0) * scale,
                color,
                life,
                max_life: life,
                sway_phase: rand::gen_range(0.0, std::f32::consts::TAU),
            });
        }
    }

    pub fn spawn_confetti_rain(&mut self, screen_w: f32, scale: f32, count: usize) {
        for _ in 0..count {
            let x = rand::gen_range(0.0, screen_w);
            let y = rand::gen_range(-50.0, -10.0);
            let speed_y = rand::gen_range(80.0, 220.0) * scale;
            let speed_x = rand::gen_range(-40.0, 40.0) * scale;
            let life = rand::gen_range(3.5, 6.0);
            let color = CONFETTI_COLORS[rand::gen_range(0, CONFETTI_COLORS.len())];
            self.confetti.push(Confetti {
                x,
                y,
                vx: speed_x,
                vy: speed_y,
                rotation: rand::gen_range(0.0, std::f32::consts::TAU),
                rotation_speed: rand::gen_range(-6.0, 6.0),
                width: rand::gen_range(8.0, 15.0) * scale,
                height: rand::gen_range(4.0, 9.0) * scale,
                color,
                life,
                max_life: life,
                sway_phase: rand::gen_range(0.0, std::f32::consts::TAU),
            });
        }
    }

    pub fn draw_confetti(&self) {
        for c in &self.confetti {
            let alpha = (c.life / c.max_life).min(1.0).clamp(0.0, 1.0);
            let color = Color::new(c.color.r, c.color.g, c.color.b, alpha);

            let cos_r = c.rotation.cos();
            let sin_r = c.rotation.sin();
            let flutter = (c.rotation * 1.6).cos().abs().max(0.18);
            let hw = c.width * 0.5 * flutter;
            let hh = c.height * 0.5;

            let p1 = vec2(
                c.x + (-hw * cos_r - -hh * sin_r),
                c.y + (-hw * sin_r + -hh * cos_r),
            );
            let p2 = vec2(
                c.x + (hw * cos_r - -hh * sin_r),
                c.y + (hw * sin_r + -hh * cos_r),
            );
            let p3 = vec2(
                c.x + (hw * cos_r - hh * sin_r),
                c.y + (hw * sin_r + hh * cos_r),
            );
            let p4 = vec2(
                c.x + (-hw * cos_r - hh * sin_r),
                c.y + (-hw * sin_r + hh * cos_r),
            );

            draw_triangle(p1, p2, p3, color);
            draw_triangle(p1, p3, p4, color);
        }
    }

    pub fn update_fx(&mut self, dt: f32) {
        let time = get_time() as f32;
        let sw = screen_width().max(1.0);
        let sh = screen_height().max(1.0);
        self.ensure_snowfall(sw, sh);
        for flake in &mut self.snowflakes {
            flake.y += flake.speed_y * dt;
            flake.x += (time * flake.sway_freq + flake.sway_phase).sin() * flake.sway_amp * dt;
            if flake.y > sh + 12.0 {
                flake.y = -12.0;
                flake.x = rand::gen_range(0.0, sw);
            }
            if flake.x < -16.0 {
                flake.x = sw + 16.0;
            } else if flake.x > sw + 16.0 {
                flake.x = -16.0;
            }
        }

        for p in self.particles.iter_mut() {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if p.sparkle {
                p.vx *= 0.96;
                p.vy += 45.0 * dt;
            }
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);

        for c in self.confetti.iter_mut() {
            c.vy += 85.0 * dt;
            c.vx += (time * 3.0 + c.sway_phase).sin() * 25.0 * dt;
            c.vx *= 0.99;
            c.x += c.vx * dt;
            c.y += c.vy * dt;
            c.rotation += c.rotation_speed * dt;
            c.life -= dt;
        }
        self.confetti.retain(|c| c.life > 0.0);

        for sw in self.shockwaves.iter_mut() {
            sw.radius += (sw.max_radius - sw.radius) * 7.0 * dt;
            sw.alpha -= dt * 1.8;
        }
        self.shockwaves.retain(|sw| sw.alpha > 0.0);

        for jump in self.wet_jumps.iter_mut() {
            jump.life -= dt;
        }

        let mut new_splashes = Vec::new();
        for jump in self.wet_jumps.iter_mut() {
            let progress = (1.0 - (jump.life / jump.max_life)).clamp(0.0, 1.0);
            if progress >= 0.65 && !jump.has_splashed {
                jump.has_splashed = true;
                new_splashes.push((jump.to_x, jump.to_y, jump.cell_size));
            }
        }
        for (tx, ty, cs) in new_splashes {
            self.spawn_wet_splash(tx, ty, cs);
        }
        self.wet_jumps.retain(|j| j.life > 0.0);

        for splash in self.wet_splashes.iter_mut() {
            splash.life -= dt;
            for bead in splash.beads.iter_mut() {
                bead.x += bead.vx * dt;
                bead.y += bead.vy * dt;
                bead.vy += 160.0 * dt;
                bead.vx *= 0.94;
                bead.vy *= 0.94;
                bead.life -= dt;
            }
            splash.beads.retain(|b| b.life > 0.0);
        }
        self.wet_splashes.retain(|s| s.life > 0.0);
    }

    fn initial_edge_for_grid(grid: &crate::game::grid::Grid) -> Option<Edge> {
        if let Some(&(r, c)) = grid.active_biomass.iter().next() {
            if r > 0 && grid.can_place_wall(Edge::Horizontal { r, c }) {
                return Some(Edge::Horizontal { r, c });
            }
            if r + 1 < grid.rows && grid.can_place_wall(Edge::Horizontal { r: r + 1, c }) {
                return Some(Edge::Horizontal { r: r + 1, c });
            }
            if c > 0 && grid.can_place_wall(Edge::Vertical { r, c }) {
                return Some(Edge::Vertical { r, c });
            }
            if c + 1 < grid.cols && grid.can_place_wall(Edge::Vertical { r, c: c + 1 }) {
                return Some(Edge::Vertical { r, c: c + 1 });
            }
        }
        let r = (grid.rows / 2).max(1).min(grid.rows.saturating_sub(1));
        let c = (grid.cols / 2).min(grid.cols.saturating_sub(1));
        if r > 0 && r < grid.rows {
            Some(Edge::Horizontal { r, c })
        } else {
            Some(Edge::Vertical {
                r: (grid.rows / 2).min(grid.rows.saturating_sub(1)),
                c: 1.min(grid.cols.saturating_sub(1)),
            })
        }
    }

    pub fn draw_and_handle_input(
        &mut self,
        state: &mut GameState,
        dt: f32,
    ) -> Option<SoundTrigger> {
        self.update_fx(dt);

        let mut sound_trigger = None;

        let screen_w = screen_width();
        let screen_h = screen_height();
        let is_portrait = screen_h > screen_w;

        // Input detection for TV remote, gamepad, and keyboard
        let up_pressed = is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W);
        let down_pressed = is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S);
        let left_pressed = is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A);
        let right_pressed = is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D);
        let action_pressed = is_key_pressed(KeyCode::Enter)
            || is_key_pressed(KeyCode::KpEnter)
            || is_key_pressed(KeyCode::Space);
        let tv_back_pressed = is_key_pressed(KeyCode::Back) || is_key_pressed(KeyCode::Menu);
        let back_pressed =
            is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) || tv_back_pressed;

        let was_tv_mode = self.tv_mode;
        if up_pressed
            || down_pressed
            || left_pressed
            || right_pressed
            || action_pressed
            || tv_back_pressed
        {
            self.tv_mode = true;
        }
        let action_for_input = action_pressed && was_tv_mode;

        let mouse_pos = mouse_position();
        let mouse_moved = (mouse_pos.0 - self.last_mouse_pos.0).abs() > 20.0
            || (mouse_pos.1 - self.last_mouse_pos.1).abs() > 20.0;
        if mouse_moved {
            self.last_mouse_pos = mouse_pos;
        }
        if is_mouse_button_pressed(MouseButton::Left)
            || (mouse_moved && is_mouse_button_down(MouseButton::Left))
        {
            self.tv_mode = false;
        }

        // Toggle pause on back button across all phases
        let back_toggled_pause = if back_pressed {
            self.is_paused = !self.is_paused;
            sound_trigger = Some(SoundTrigger::ButtonClick);
            true
        } else {
            false
        };

        // Reset state on level change
        if state.current_level_idx != self.last_level_idx {
            self.last_level_idx = state.current_level_idx;
            self.selected_edge = None;
            self.is_paused = false;
            self.modal_selected_button = 1;
            self.pan_offset = (0.0, 0.0);
            self.drag_start = None;
            self.is_dragging = false;
            self.confetti.clear();
            self.celebration_spawned = false;
        }

        if state.phase != GamePhase::Victory && state.phase != GamePhase::Defeat {
            self.celebration_spawned = false;
        }

        // Initialize edge selection if not set
        if self.selected_edge.is_none() && state.phase == GamePhase::PlayerTurn {
            self.selected_edge = Self::initial_edge_for_grid(&state.grid);
        }

        // TV / Remote edge navigation
        if self.tv_mode && !self.is_paused && state.phase == GamePhase::PlayerTurn {
            let nav_dir = if up_pressed {
                Some((0, -1))
            } else if down_pressed {
                Some((0, 1))
            } else if left_pressed {
                Some((-1, 0))
            } else if right_pressed {
                Some((1, 0))
            } else {
                None
            };

            if let Some(dir) = nav_dir {
                if let Some(cur) = self.selected_edge {
                    if let Some(next) = navigate_edge(cur, dir, state.grid.rows, state.grid.cols) {
                        self.selected_edge = Some(next);
                        sound_trigger = Some(SoundTrigger::BiomassTick);
                    }
                } else {
                    self.selected_edge = Self::initial_edge_for_grid(&state.grid);
                }
            }
        }

        // Dynamic, responsive UI scaling factor:
        let scale = if is_portrait {
            (screen_w / 500.0).clamp(1.0, 4.0)
        } else {
            (screen_h / 650.0).clamp(1.0, 4.0)
        };

        // 10-foot TV safe margin (5% overscan padding)
        let is_tv = self.tv_mode;
        let safe_x = if is_tv { screen_w * 0.05 } else { 0.0 };
        let safe_y = if is_tv { screen_h * 0.05 } else { 0.0 };

        // Scaled layout constants
        let header_h = if is_portrait {
            52.0 * scale
        } else {
            42.0 * scale
        };
        let stats_h = if is_portrait {
            52.0 * scale
        } else {
            42.0 * scale
        };
        let banner_h = if is_portrait {
            48.0 * scale
        } else {
            42.0 * scale
        };
        let grid_bottom_margin = 20.0 * scale;

        // 1. Midnight Navy New Year Backdrop with ambient snow & gold dust
        clear_background(MIDNIGHT_BG);
        let t = get_time() as f32;

        // 2. Draw Header
        self.draw_header(state, screen_w, safe_x, safe_y, header_h, scale);

        // 3. Draw Stats Bar
        let stats_y = safe_y + header_h;
        self.draw_stats_bar(state, screen_w, safe_x, stats_y, stats_h, scale);

        // Header fairy-light garland drawn after stats bar so halos glow cleanly over both
        let header_lights = ((screen_w / (52.0 * scale)) as usize).clamp(8, 28);
        draw_fairy_light_strip(
            18.0 * scale,
            stats_y,
            screen_w - 18.0 * scale,
            stats_y,
            header_lights,
            t,
            scale,
        );

        // 3b. Gentle ambient snow & gold dust in the banner and margin area
        self.draw_snowfall(0.0, 0.0, scale, t);

        // 4. Draw Level Banner
        let level_banner_y = stats_y + stats_h;
        self.draw_level_banner(state, screen_w, level_banner_y, scale);

        // 5. Draw Grid & Interactive Workspace
        #[cfg(not(target_arch = "wasm32"))]
        let grid_top = level_banner_y + banner_h + 6.0 * scale;
        #[cfg(target_arch = "wasm32")]
        let grid_top = level_banner_y + banner_h;
        let side_margin = 12.0 * scale + safe_x;
        let viewport_w = (screen_w - side_margin * 2.0).max(200.0);
        let viewport_h = (screen_h - grid_top - grid_bottom_margin - safe_y).max(200.0);
        let viewport_x = (screen_w - viewport_w) / 2.0;
        let viewport_y = grid_top;

        let grid_sound = self.draw_grid(
            state,
            viewport_x,
            viewport_y,
            viewport_w,
            viewport_h,
            scale,
            action_for_input,
        );
        if grid_sound.is_some() {
            sound_trigger = grid_sound;
        }

        // 6. Draw In-Game Pause Menu if paused
        if self.is_paused {
            let pause_sound = self.draw_pause_menu(
                state,
                screen_w,
                screen_h,
                scale,
                up_pressed,
                down_pressed,
                action_for_input,
                back_pressed && !back_toggled_pause,
            );
            if pause_sound.is_some() {
                sound_trigger = pause_sound;
            }
            return sound_trigger;
        }

        // 7. Draw Win / Loss Modal Overlay
        if state.phase == GamePhase::Victory || state.phase == GamePhase::Defeat {
            let modal_sound = self.draw_modal(
                state,
                screen_w,
                screen_h,
                scale,
                left_pressed,
                right_pressed,
                action_for_input,
            );
            if modal_sound.is_some() {
                sound_trigger = modal_sound;
            }
        }

        sound_trigger
    }

    fn draw_header(
        &self,
        state: &GameState,
        screen_w: f32,
        safe_x: f32,
        safe_y: f32,
        header_h: f32,
        scale: f32,
    ) {
        // Midnight Navy Header Bar with champagne-gold trim
        draw_rectangle(0.0, 0.0, screen_w, safe_y + header_h, MIDNIGHT_BG);
        draw_line(
            0.0,
            safe_y + header_h,
            screen_w,
            safe_y + header_h,
            2.5 * scale,
            CHAMPAGNE_GOLD,
        );

        let title = &state.locales.header.title;
        let font_size = 26.0 * scale;
        let title_dim = self.measure_text_str(title, font_size);

        let title_x = 16.0 * scale + safe_x;
        self.draw_text_str(
            title,
            title_x,
            safe_y + header_h * 0.68,
            font_size,
            CHAMPAGNE_GOLD,
        );

        let subtitle = &state.locales.header.subtitle;
        let subtitle_x = title_x + title_dim.width + 16.0 * scale;
        let subtitle_font_size = 12.0 * scale;
        let sub_dim = self.measure_text_str(subtitle, subtitle_font_size);

        // Render subtitle if horizontal space permits
        if subtitle_x + sub_dim.width < screen_w - 10.0 * scale - safe_x {
            self.draw_text_str(
                subtitle,
                subtitle_x,
                safe_y + header_h * 0.64,
                subtitle_font_size,
                FROST_WHITE,
            );
        }
    }

    fn draw_stats_bar(
        &self,
        state: &GameState,
        screen_w: f32,
        safe_x: f32,
        y: f32,
        h: f32,
        scale: f32,
    ) {
        // Midnight Indigo Stats Container
        draw_rectangle(0.0, y, screen_w, h, MIDNIGHT_PANEL);
        draw_line(0.0, y + h, screen_w, y + h, 1.8 * scale, MIDNIGHT_DIVIDER);

        let available_w = screen_w - safe_x * 2.0;
        let item_w = available_w / 4.0;

        // Turn
        self.draw_stat_item(
            &state.locales.stats.turn,
            &state.turn_number.to_string(),
            safe_x,
            y,
            item_w,
            h,
            WHITE,
            scale,
        );

        // Walls Remaining
        let walls_text = format!("{} / {}", state.walls_left, state.level.walls_per_turn);
        let walls_color = if state.walls_left > 0 {
            ICE_CYAN
        } else {
            CHAMPAGNE_GOLD
        };
        self.draw_stat_item(
            &state.locales.stats.walls,
            &walls_text,
            safe_x + item_w,
            y,
            item_w,
            h,
            walls_color,
            scale,
        );

        // Active Biomass
        let bio_count = state.grid.count_biomass();
        let bio_text = bio_count.to_string();
        let bio_color = FESTIVE_EMERALD;
        self.draw_stat_item(
            &state.locales.stats.biomass,
            &bio_text,
            safe_x + item_w * 2.0,
            y,
            item_w,
            h,
            bio_color,
            scale,
        );

        // Max Capacity
        let max_text = state.level.max_threshold.to_string();
        self.draw_stat_item(
            &state.locales.stats.max,
            &max_text,
            safe_x + item_w * 3.0,
            y,
            item_w,
            h,
            FESTIVE_RUBY,
            scale,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_stat_item(
        &self,
        label: &str,
        value: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        val_color: Color,
        scale: f32,
    ) {
        let label_size = 12.0 * scale;
        let val_size = 20.0 * scale;

        let label_dim = self.measure_text_str(label, label_size);
        let val_dim = self.measure_text_str(value, val_size);

        let label_x = x + (w - label_dim.width) / 2.0;
        let val_x = x + (w - val_dim.width) / 2.0;

        self.draw_text_str(
            label,
            label_x.max(x + 2.0),
            y + h * 0.38,
            label_size,
            Color::from_rgba(148, 163, 184, 255),
        );
        self.draw_text_str(value, val_x.max(x + 2.0), y + h * 0.82, val_size, val_color);
    }

    fn draw_level_banner(&self, state: &GameState, screen_w: f32, y: f32, scale: f32) {
        let text = format!("☣ {}", state.level_title());
        let mut font_size = 26.0 * scale;
        let mut dimensions = self.measure_text_str(&text, font_size);

        // Dynamically shrink font size if text is too wide for screen
        let max_w = screen_w - 30.0 * scale;
        if dimensions.width > max_w {
            let ratio = (max_w / dimensions.width).clamp(0.65, 1.0);
            font_size *= ratio;
            dimensions = self.measure_text_str(&text, font_size);
        }

        let box_h = 42.0 * scale;
        let box_w = (dimensions.width + 32.0 * scale).min(screen_w - 20.0 * scale);
        let box_x = (screen_w - box_w) / 2.0;

        let draw_x = (screen_w - dimensions.width) / 2.0;
        let text_x = draw_x.max(box_x + 8.0);
        let text_y = y + box_h * 0.70;
        self.draw_text_str(&text, text_x, text_y, font_size, FROST_WHITE);

        // Subtle champagne sparkles flanking the level title
        let t = get_time() as f32;
        let twinkle = (t * 2.6).sin() * 0.5 + 0.5;
        let sparkle_r = (4.5 + 2.0 * twinkle) * scale;
        let sparkle_col = Color::new(
            CHAMPAGNE_GOLD.r,
            CHAMPAGNE_GOLD.g,
            CHAMPAGNE_GOLD.b,
            0.55 + 0.4 * twinkle,
        );
        if text_x > 24.0 * scale {
            draw_sparkle(
                text_x - 16.0 * scale,
                y + box_h * 0.50,
                sparkle_r,
                sparkle_col,
            );
        }
        let right_x = text_x + dimensions.width + 16.0 * scale;
        if right_x < screen_w - 16.0 * scale {
            draw_sparkle(right_x, y + box_h * 0.50, sparkle_r, sparkle_col);
        }
    }

    fn draw_button(
        &self,
        label: &str,
        rect: Rect,
        mouse_pos: (f32, f32),
        font_size: f32,
        is_focused: bool,
    ) {
        let hovered = rect.contains(mouse_pos.into());
        let active = hovered || is_focused;
        let t = get_time() as f32;
        let pulse = if is_focused {
            (t * 7.0).sin() * 0.5 + 0.5
        } else {
            0.0
        };

        let bg_color = if active {
            Color::from_rgba(38, 62, 114, 255) // Festive Royal Indigo
        } else {
            MIDNIGHT_PANEL
        };
        let border_color = if is_focused {
            Color::from_rgba(
                255,
                (210.0 + 40.0 * pulse) as u8,
                (110.0 + 115.0 * pulse) as u8,
                255,
            )
        } else if hovered {
            FESTIVE_EMERALD
        } else {
            CHAMPAGNE_GOLD
        };

        let border_w = if is_focused { 3.5 } else { 2.0 };

        if is_focused {
            draw_rectangle_lines(
                rect.x - 3.0,
                rect.y - 3.0,
                rect.w + 6.0,
                rect.h + 6.0,
                1.5,
                Color::from_rgba(255, 212, 102, (120.0 + 100.0 * pulse) as u8),
            );
        }

        draw_rectangle(rect.x, rect.y, rect.w, rect.h, bg_color);
        draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, border_w, border_color);

        let mut current_font_size = font_size;
        let mut dim = self.measure_text_str(label, current_font_size);
        if dim.width > rect.w - 4.0 {
            current_font_size *= (rect.w - 4.0) / dim.width;
            dim = self.measure_text_str(label, current_font_size);
        }

        let text_x = rect.x + (rect.w - dim.width) / 2.0;
        let text_y = rect.y + (rect.h + dim.height) / 2.0 - 2.0;
        self.draw_text_str(label, text_x, text_y, current_font_size, WHITE);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_pause_menu(
        &mut self,
        state: &mut GameState,
        screen_w: f32,
        screen_h: f32,
        scale: f32,
        up_pressed: bool,
        down_pressed: bool,
        action_pressed: bool,
        back_pressed: bool,
    ) -> Option<SoundTrigger> {
        let mut sound_trigger = None;

        // Dark midnight backdrop
        draw_rectangle(
            0.0,
            0.0,
            screen_w,
            screen_h,
            Color::from_rgba(8, 12, 28, 220),
        );

        let card_w = (340.0 * scale).min(screen_w - 30.0);
        let card_h = (250.0 * scale).min(screen_h - 30.0);
        let card_x = (screen_w - card_w) / 2.0;
        let card_y = (screen_h - card_h) / 2.0;

        // Midnight indigo container with champagne-gold border
        draw_rectangle(card_x, card_y, card_w, card_h, MIDNIGHT_PANEL);
        draw_rectangle_lines(card_x, card_y, card_w, card_h, 3.0 * scale, CHAMPAGNE_GOLD);

        // Title: PAUSED
        let title = &state.locales.modal.pause;
        let title_size = 24.0 * scale;
        let title_dim = self.measure_text_str(title, title_size);
        self.draw_text_str(
            title,
            card_x + (card_w - title_dim.width) / 2.0,
            card_y + 40.0 * scale,
            title_size,
            CHAMPAGNE_GOLD,
        );

        if up_pressed {
            self.pause_selected_button = if self.pause_selected_button == 0 {
                2
            } else {
                self.pause_selected_button - 1
            };
            sound_trigger = Some(SoundTrigger::BiomassTick);
        } else if down_pressed {
            self.pause_selected_button = (self.pause_selected_button + 1) % 3;
            sound_trigger = Some(SoundTrigger::BiomassTick);
        }

        if back_pressed {
            self.is_paused = false;
            sound_trigger = Some(SoundTrigger::ButtonClick);
            return sound_trigger;
        }

        let mouse_pos = mouse_position();
        let clicked = is_mouse_button_released(MouseButton::Left);

        let btn_w = card_w - 48.0 * scale;
        let btn_h = 36.0 * scale;
        let btn_spacing = 14.0 * scale;
        let start_y = card_y + 68.0 * scale;

        let labels = [
            &state.locales.modal.resume,
            &state.locales.modal.restart,
            &state.locales.modal.exit,
        ];

        for (i, label) in labels.iter().enumerate() {
            let by = start_y + i as f32 * (btn_h + btn_spacing);
            let rect = Rect::new(card_x + 24.0 * scale, by, btn_w, btn_h);
            let is_focused = self.tv_mode && self.pause_selected_button == i;
            self.draw_button(label, rect, mouse_pos, 15.0 * scale, is_focused);

            if (clicked && rect.contains(mouse_pos.into())) || (action_pressed && is_focused) {
                sound_trigger = Some(SoundTrigger::ButtonClick);
                match i {
                    0 => {
                        self.is_paused = false;
                    }
                    1 => {
                        state.reset_level();
                        self.confetti.clear();
                        self.selected_edge = None;
                        self.is_paused = false;
                    }
                    2 => {
                        #[cfg(target_os = "android")]
                        crate::android::finish_activity();
                        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
                        std::process::exit(0);
                        #[cfg(target_arch = "wasm32")]
                        {
                            self.is_paused = false;
                            state.reset_level();
                        }
                    }
                    _ => {}
                }
            }
        }

        sound_trigger
    }

    fn draw_edge_reticle(
        &self,
        edge: Edge,
        gx: f32,
        gy: f32,
        cell_size: f32,
        color: Color,
        scale: f32,
    ) {
        let t = get_time() as f32;
        let pulse = (t * 8.0).sin() * 0.5 + 0.5;

        let (x1, y1, x2, y2) = match edge {
            Edge::Horizontal { r, c } => {
                let wx = gx + c as f32 * cell_size;
                let wy = gy + r as f32 * cell_size;
                (wx, wy, wx + cell_size, wy)
            }
            Edge::Vertical { r, c } => {
                let wx = gx + c as f32 * cell_size;
                let wy = gy + r as f32 * cell_size;
                (wx, wy, wx, wy + cell_size)
            }
        };

        // Pulsing outer aura
        let aura_alpha = (60.0 + 120.0 * pulse) as u8;
        let mut aura_color = color;
        aura_color.a = aura_alpha as f32 / 255.0;
        draw_line(x1, y1, x2, y2, (10.0 + 6.0 * pulse) * scale, aura_color);

        // Core bright line
        draw_line(x1, y1, x2, y2, 5.0 * scale, color);

        // White core beam
        draw_line(x1, y1, x2, y2, 2.0 * scale, WHITE);

        // Reticle endpoint targeting caps
        let cap_r = (5.0 + 2.5 * pulse) * scale;
        draw_circle(x1, y1, cap_r, color);
        draw_circle(x1, y1, cap_r * 0.5, WHITE);
        draw_circle(x2, y2, cap_r, color);
        draw_circle(x2, y2, cap_r * 0.5, WHITE);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_grid(
        &mut self,
        state: &mut GameState,
        viewport_x: f32,
        viewport_y: f32,
        viewport_w: f32,
        viewport_h: f32,
        scale: f32,
        action_pressed: bool,
    ) -> Option<SoundTrigger> {
        let mut sound_trigger = None;

        let rows = state.grid.rows;
        let cols = state.grid.cols;

        // Cell size scaling rule:
        // - On Android: Grid cell scaling caps at 6x6 on mobile phones, but fits all levels in TV/remote mode.
        // - On Web & Native Desktop: Grid cells scale to fit all levels (up to 10x10).
        #[cfg(target_os = "android")]
        let (max_cols, max_rows) = if self.tv_mode {
            (cols as f32, rows as f32)
        } else {
            ((cols as f32).min(6.0), (rows as f32).min(6.0))
        };

        #[cfg(not(target_os = "android"))]
        let (max_cols, max_rows) = (cols as f32, rows as f32);

        let min_cell_size = 48.0 * scale;
        let cell_size_w = (viewport_w - 12.0 * scale) / max_cols;
        let cell_size_h = (viewport_h - 12.0 * scale) / max_rows;
        let cell_size = cell_size_w.min(cell_size_h).max(min_cell_size);

        let grid_total_w = cols as f32 * cell_size;
        let grid_total_h = rows as f32 * cell_size;

        let mouse_pos = mouse_position();
        let mouse_down = is_mouse_button_down(MouseButton::Left);
        let mouse_pressed = is_mouse_button_pressed(MouseButton::Left);
        let mouse_released = is_mouse_button_released(MouseButton::Left);
        let (wheel_x, wheel_y) = mouse_wheel();

        // 1. Mouse wheel / Trackpad scrolling
        if wheel_y != 0.0 || wheel_x != 0.0 {
            let scroll_speed = 30.0 * scale;
            if wheel_y != 0.0 {
                self.pan_offset.1 += wheel_y * scroll_speed;
            }
            if wheel_x != 0.0 {
                self.pan_offset.0 -= wheel_x * scroll_speed;
            }
        }

        // 2. Drag / Swipe Panning Logic
        let in_viewport = mouse_pos.0 >= viewport_x
            && mouse_pos.0 <= viewport_x + viewport_w
            && mouse_pos.1 >= viewport_y
            && mouse_pos.1 <= viewport_y + viewport_h;

        if mouse_pressed && in_viewport {
            self.drag_start = Some(mouse_pos);
            self.is_dragging = false;
        }

        if mouse_down {
            if let Some(start) = self.drag_start {
                let dx = mouse_pos.0 - start.0;
                let dy = mouse_pos.1 - start.1;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq > (6.0 * scale) * (6.0 * scale) {
                    self.is_dragging = true;
                }

                if self.is_dragging {
                    self.pan_offset.0 += dx;
                    self.pan_offset.1 += dy;
                    self.drag_start = Some(mouse_pos);
                }
            }
        }

        let was_dragging = self.is_dragging;
        if mouse_released {
            self.drag_start = None;
            self.is_dragging = false;
        }

        let pad = 6.0 * scale;
        let box_w = grid_total_w + pad * 2.0;
        let box_h = grid_total_h + pad * 2.0;

        // 3. Pan clamping (including boundary padding so left/right/top/bottom borders are 100% scrollable and visible)
        if let Some(edge) = self.selected_edge {
            if self.tv_mode && !was_dragging {
                let (ex, ey) = edge_midpoint(edge, 0.0, 0.0, cell_size);
                if box_w > viewport_w {
                    let target_pan_x =
                        (viewport_w / 2.0 - ex).clamp(viewport_w - grid_total_w - pad, pad);
                    self.pan_offset.0 += (target_pan_x - self.pan_offset.0) * 0.15;
                }
                if box_h > viewport_h {
                    let target_pan_y =
                        (viewport_h / 2.0 - ey).clamp(viewport_h - grid_total_h - pad, pad);
                    self.pan_offset.1 += (target_pan_y - self.pan_offset.1) * 0.15;
                }
            }
        }

        if box_w <= viewport_w {
            self.pan_offset.0 = (viewport_w - grid_total_w) / 2.0;
        } else {
            let min_pan_x = viewport_w - grid_total_w - pad;
            let max_pan_x = pad;
            self.pan_offset.0 = self.pan_offset.0.clamp(min_pan_x, max_pan_x);
        }

        if box_h <= viewport_h {
            self.pan_offset.1 = (viewport_h - grid_total_h) / 2.0;
        } else {
            let min_pan_y = viewport_h - grid_total_h - pad;
            let max_pan_y = pad;
            self.pan_offset.1 = self.pan_offset.1.clamp(min_pan_y, max_pan_y);
        }

        // Recreate render target texture if viewport dimensions change
        let rt_w = (viewport_w as u32).max(1);
        let rt_h = (viewport_h as u32).max(1);
        if self.render_target.as_ref().is_none_or(|rt| {
            rt.texture.width() as u32 != rt_w || rt.texture.height() as u32 != rt_h
        }) {
            self.render_target = Some(render_target(rt_w, rt_h));
        }

        let rt = self.render_target.as_ref().unwrap();
        let render_texture = rt.texture.clone();

        // Set camera to render target texture for pixel-perfect smooth sub-pixel scrolling
        let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, viewport_w, viewport_h));
        camera.render_target = Some(rt.clone());
        set_camera(&camera);

        let t = get_time() as f32;
        clear_background(MIDNIGHT_BG);

        // Ambient snow & gold dust behind the grid plate (keeps tiles clean)
        self.draw_snowfall(-viewport_x, -viewport_y, scale, t);

        let gx = self.pan_offset.0;
        let gy = self.pan_offset.1;

        // 4. Draw Solid Scrollable Grid Frame with Festive Gold & Fairy-Light Border
        let box_x = gx - pad;
        let box_y = gy - pad;

        // Solid background plate behind grid
        draw_rectangle(box_x, box_y, box_w, box_h, MIDNIGHT_PANEL);

        // Champagne-gold outer frame
        draw_rectangle_lines(box_x, box_y, box_w, box_h, 5.0 * scale, CHAMPAGNE_GOLD);

        // Crisp frost inner accent line
        draw_rectangle_lines(
            box_x + 2.5 * scale,
            box_y + 2.5 * scale,
            box_w - 5.0 * scale,
            box_h - 5.0 * scale,
            1.5 * scale,
            Color::from_rgba(200, 232, 255, 190),
        );

        // Twinkling fairy lights along top & bottom edges of the grid frame
        let h_lights = ((box_w / (56.0 * scale)) as usize).clamp(5, 20);
        draw_fairy_light_strip(
            box_x + 8.0 * scale,
            box_y,
            box_x + box_w - 8.0 * scale,
            box_y,
            h_lights,
            t,
            scale,
        );
        draw_fairy_light_strip(
            box_x + 8.0 * scale,
            box_y + box_h,
            box_x + box_w - 8.0 * scale,
            box_y + box_h,
            h_lights,
            t + 0.8,
            scale,
        );
        let v_lights = ((box_h / (56.0 * scale)) as usize).clamp(4, 16);
        if v_lights >= 3 {
            draw_fairy_light_strip(
                box_x,
                box_y + 32.0 * scale,
                box_x,
                box_y + box_h - 32.0 * scale,
                v_lights - 2,
                t + 1.4,
                scale,
            );
            draw_fairy_light_strip(
                box_x + box_w,
                box_y + 32.0 * scale,
                box_x + box_w,
                box_y + box_h - 32.0 * scale,
                v_lights - 2,
                t + 2.1,
                scale,
            );
        }

        // 5. Render Checkered Grid Cells
        for r in 0..rows {
            for c in 0..cols {
                let cx = gx + c as f32 * cell_size;
                let cy = gy + r as f32 * cell_size;

                // Coarse culling for performance on huge grids
                if cx + cell_size < -50.0
                    || cx > viewport_w + 50.0
                    || cy + cell_size < -50.0
                    || cy > viewport_h + 50.0
                {
                    continue;
                }

                let cell_type = state.grid.get_cell(r, c);

                match cell_type {
                    CellType::Empty => {
                        draw_empty_tile(cx, cy, cell_size, r, c);
                    }
                    CellType::Biomass => {
                        let active_target_jump =
                            self.wet_jumps.iter().find(|j| j.to_r == r && j.to_c == c);
                        let active_parent_jump = self
                            .wet_jumps
                            .iter()
                            .find(|j| j.from_r == r && j.from_c == c);

                        let (is_in_flight, bloom_s) = if let Some(jump) = active_target_jump {
                            let prog = (1.0 - (jump.life / jump.max_life)).clamp(0.0, 1.0);
                            if prog < 0.65 {
                                (true, 0.0)
                            } else {
                                (false, ((prog - 0.65) / 0.35).clamp(0.0, 1.0))
                            }
                        } else {
                            (false, 1.0)
                        };

                        if is_in_flight {
                            // Target cell is not yet occupied by biomass (droplet is still airborne)
                            draw_empty_tile(cx, cy, cell_size, r, c);
                        } else {
                            if bloom_s < 1.0 {
                                // Draw base empty checkered tile underneath
                                draw_empty_tile(cx, cy, cell_size, r, c);
                            }

                            // Biomass background tile (fades in smoothly with landing)
                            let bg_alpha = (bloom_s * 1.8).min(1.0);
                            draw_rectangle(
                                cx + 1.0,
                                cy + 1.0,
                                cell_size - 2.0,
                                cell_size - 2.0,
                                Color::new(0.82, 0.98, 0.90, bg_alpha),
                            );
                            draw_rectangle_lines(
                                cx + 1.0,
                                cy + 1.0,
                                cell_size - 2.0,
                                cell_size - 2.0,
                                1.5,
                                Color::new(0.0, 0.9, 0.46, bg_alpha * 0.78),
                            );

                            // Elastic bloom scale for newly landing cell
                            let growth_scale = if bloom_s < 1.0 {
                                (1.0 - (-5.0 * bloom_s).exp()
                                    * (std::f32::consts::PI * 2.5 * bloom_s).cos())
                                .max(0.0)
                            } else {
                                1.0
                            };

                            // Parent cell recoil pulse
                            let parent_pulse = if let Some(p_jump) = active_parent_jump {
                                let p_prog =
                                    (1.0 - (p_jump.life / p_jump.max_life)).clamp(0.0, 1.0);
                                if p_prog < 0.35 {
                                    ((1.0 - p_prog / 0.35) * std::f32::consts::PI).sin()
                                        * (-3.0 * scale)
                                } else {
                                    0.0
                                }
                            } else {
                                0.0
                            };

                            let center_x = cx + cell_size / 2.0;
                            let center_y = cy + cell_size / 2.0;
                            let pulse =
                                (t * 4.0 + (r + c) as f32).sin() * (2.5 * scale) + parent_pulse;
                            let base_r = (cell_size * 0.28 + pulse) * growth_scale;
                            let core_alpha = (bloom_s * 2.0).min(1.0);

                            draw_circle(
                                center_x,
                                center_y,
                                base_r * 1.5,
                                Color::new(0.0, 0.9, 0.46, core_alpha * 0.2),
                            );
                            draw_circle(
                                center_x,
                                center_y,
                                base_r * 1.2,
                                Color::new(0.0, 0.9, 0.46, core_alpha * 0.4),
                            );
                            draw_circle(
                                center_x,
                                center_y,
                                base_r,
                                Color::new(0.0, 0.9, 0.46, core_alpha),
                            );

                            for i in 0..4 {
                                let angle = t * 2.8
                                    + (i as f32 * std::f32::consts::TAU / 4.0)
                                    + (1.0 - bloom_s) * 4.0;
                                let orbit_radius = base_r * 0.55;
                                let ox = center_x + angle.cos() * orbit_radius;
                                let oy = center_y + angle.sin() * orbit_radius;
                                draw_circle(
                                    ox,
                                    oy,
                                    base_r * 0.28,
                                    Color::new(0.41, 0.94, 0.68, core_alpha),
                                );
                            }

                            draw_circle(
                                center_x - base_r * 0.25,
                                center_y - base_r * 0.25,
                                base_r * 0.28,
                                Color::new(1.0, 0.98, 0.88, core_alpha),
                            );
                        }
                    }
                    CellType::Obstacle => {
                        draw_empty_tile(cx, cy, cell_size, r, c);
                        let variant = (r * 37 + c * 19) % self.stone_textures.len();
                        draw_texture_ex(
                            &self.stone_textures[variant],
                            cx,
                            cy,
                            WHITE,
                            DrawTextureParams {
                                dest_size: Some(vec2(cell_size, cell_size)),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
        }

        // 6. Mouse Hover & Edge Detection (relative to grid inside viewport)
        self.hovered_edge = None;
        let rel_x = mouse_pos.0 - viewport_x - self.pan_offset.0;
        let rel_y = mouse_pos.1 - viewport_y - self.pan_offset.1;

        if state.phase == GamePhase::PlayerTurn
            && !was_dragging
            && in_viewport
            && rel_x >= 0.0
            && rel_x <= grid_total_w
            && rel_y >= 0.0
            && rel_y <= grid_total_h
        {
            let c = (rel_x / cell_size).floor() as usize;
            let r = (rel_y / cell_size).floor() as usize;

            if c < cols && r < rows {
                let dist_top = rel_y - (r as f32 * cell_size);
                let dist_bottom = ((r + 1) as f32 * cell_size) - rel_y;
                let dist_left = rel_x - (c as f32 * cell_size);
                let dist_right = ((c + 1) as f32 * cell_size) - rel_x;

                let min_dist = dist_top.min(dist_bottom).min(dist_left).min(dist_right);

                let edge = if min_dist == dist_top {
                    Edge::Horizontal { r, c }
                } else if min_dist == dist_bottom {
                    Edge::Horizontal { r: r + 1, c }
                } else if min_dist == dist_left {
                    Edge::Vertical { r, c }
                } else {
                    Edge::Vertical { r, c: c + 1 }
                };

                if state.placed_walls_this_turn.contains(&edge)
                    || (state.walls_left > 0 && state.grid.can_place_wall(edge))
                {
                    if self.suppressed_hover_edge == Some(edge) {
                        // Suppress hover highlight right after wall removal until cursor moves
                    } else {
                        self.hovered_edge = Some(edge);
                        if self.suppressed_hover_edge.is_some()
                            && self.suppressed_hover_edge != Some(edge)
                        {
                            self.suppressed_hover_edge = None;
                        }
                    }
                }
            }
        }

        // 7. Draw Hovered Edge Highlight & Click Handler
        if let Some(edge) = self.hovered_edge {
            let is_in_construction = state.placed_walls_this_turn.contains(&edge);
            let highlight_color = if is_in_construction {
                FESTIVE_RUBY // Red warning highlight for removal
            } else {
                ICE_CYAN // Frost-cyan highlight for placement
            };

            self.draw_edge_highlight(edge, gx, gy, cell_size, cell_size, highlight_color, scale);

            if mouse_released && !was_dragging {
                sound_trigger = self.try_toggle_wall(state, edge, gx, gy, cell_size, true);
            }
        }

        // 7b. Draw TV / Remote Focus Reticle & Handle Action Placement
        if self.tv_mode && !self.is_paused && state.phase == GamePhase::PlayerTurn {
            if let Some(edge) = self.selected_edge {
                let is_in_construction = state.placed_walls_this_turn.contains(&edge);
                let reticle_color = if is_in_construction {
                    FESTIVE_RUBY // Red warning for removal
                } else {
                    ICE_CYAN // Frost-cyan for placement
                };

                self.draw_edge_reticle(edge, gx, gy, cell_size, reticle_color, scale);

                if action_pressed {
                    sound_trigger = self.try_toggle_wall(state, edge, gx, gy, cell_size, false);
                }
            }
        }

        // 8. Render Barricade Walls (Permanent Cyan & In-Construction Hazard Amber)
        for r in 0..=rows {
            for c in 0..cols {
                let edge = Edge::Horizontal { r, c };
                if state.grid.get_edge(edge) == EdgeState::Wall {
                    let wx = gx + c as f32 * cell_size;
                    let wy = gy + r as f32 * cell_size;
                    let is_in_construction = state.placed_walls_this_turn.contains(&edge);
                    draw_wall_barricade(wx, wy, wx + cell_size, wy, is_in_construction, t, scale);
                }
            }
        }

        for r in 0..rows {
            for c in 0..=cols {
                let edge = Edge::Vertical { r, c };
                if state.grid.get_edge(edge) == EdgeState::Wall {
                    let wx = gx + c as f32 * cell_size;
                    let wy = gy + r as f32 * cell_size;
                    let is_in_construction = state.placed_walls_this_turn.contains(&edge);
                    draw_wall_barricade(wx, wy, wx, wy + cell_size, is_in_construction, t, scale);
                }
            }
        }

        // 9. Particle FX, Wet Droplet Jumps, Splashes & Shockwaves
        for event in &state.newly_cloned_this_step {
            let from_cx = gx + (event.from.1 as f32 + 0.5) * cell_size;
            let from_cy = gy + (event.from.0 as f32 + 0.5) * cell_size;
            let to_cx = gx + (event.to.1 as f32 + 0.5) * cell_size;
            let to_cy = gy + (event.to.0 as f32 + 0.5) * cell_size;
            self.spawn_clone_fx(CloneFxParams {
                from_r: event.from.0,
                from_c: event.from.1,
                to_r: event.to.0,
                to_c: event.to.1,
                from_x: from_cx,
                from_y: from_cy,
                to_x: to_cx,
                to_y: to_cy,
                cell_size,
            });
        }
        state.newly_cloned_this_step.clear();

        for &(r, c) in &state.newly_starved_this_step {
            let cx = gx + (c as f32 + 0.5) * cell_size;
            let cy = gy + (r as f32 + 0.5) * cell_size;
            self.spawn_firework(cx, cy, cell_size);
        }
        state.newly_starved_this_step.clear();

        // 9a. Draw Wet Biomass Droplet Jumps (Smooth, Viscous Parabolic Leaps)
        for jump in &self.wet_jumps {
            let progress = (1.0 - (jump.life / jump.max_life)).clamp(0.0, 1.0);

            if progress < 0.65 {
                let p_flight = (progress / 0.65).clamp(0.0, 1.0);
                // Hermite smoothstep easing for tangible organic weight
                let p = p_flight * p_flight * (3.0 - 2.0 * p_flight);

                let arc_h = jump.cell_size * 0.42;
                let x_base = jump.from_x + (jump.to_x - jump.from_x) * p;
                let y_base = jump.from_y + (jump.to_y - jump.from_y) * p;
                let y_arc = -arc_h * 4.0 * p * (1.0 - p);
                let drop_x = x_base;
                let drop_y = y_base + y_arc;

                // Motion vector & orientation for squash and stretch
                let dx = jump.to_x - jump.from_x;
                let dy = jump.to_y - jump.from_y - arc_h * 4.0 * (1.0 - 2.0 * p);
                let len = (dx * dx + dy * dy).sqrt().max(0.001);
                let dir_x = dx / len;
                let dir_y = dy / len;

                let v_speed = 4.0 * p * (1.0 - p);
                let stretch = 1.0 + 0.65 * v_speed;
                let squash = 1.0 / stretch.sqrt();

                // Fluid surface tension oscillation (wobble)
                let wobble = ((p * 26.0 + jump.seed).sin()) * 0.12 * (1.0 - p * 0.4);
                let base_r = jump.cell_size * 0.22 * (1.0 + wobble);

                // Viscous liquid neck / stretching filament during early flight (p < 0.45)
                if p < 0.45 {
                    let neck_fade = 1.0 - (p / 0.45);
                    let steps = 10;
                    let mut prev_pt = (jump.from_x, jump.from_y);
                    for i in 1..=steps {
                        let u = i as f32 / steps as f32;
                        let ux = jump.from_x + (drop_x - jump.from_x) * u;
                        let uy = jump.from_y + (drop_y - jump.from_y) * u
                            - (arc_h * 0.5) * (4.0 * u * (1.0 - u)) * neck_fade;
                        let taper = 1.0 - 0.65 * (4.0 * u * (1.0 - u));
                        let w = (jump.cell_size * 0.20 * neck_fade * taper).max(1.5 * scale);
                        draw_line(
                            prev_pt.0,
                            prev_pt.1,
                            ux,
                            uy,
                            w * 1.5,
                            Color::new(0.0, 0.9, 0.46, neck_fade * 0.35),
                        );
                        draw_line(
                            prev_pt.0,
                            prev_pt.1,
                            ux,
                            uy,
                            w,
                            Color::new(0.0, 0.9, 0.46, neck_fade * 0.85),
                        );
                        draw_line(
                            prev_pt.0,
                            prev_pt.1,
                            ux,
                            uy,
                            (w * 0.45).max(1.0),
                            Color::new(0.41, 0.94, 0.68, neck_fade * 0.95),
                        );
                        prev_pt = (ux, uy);
                    }
                }

                // Trailing micro-droplets (bead-on-a-string capillary effect)
                if p >= 0.18 {
                    let trails = [0.08, 0.16];
                    for (idx, &lag) in trails.iter().enumerate() {
                        let tp_flight = (p_flight - lag).max(0.0);
                        let tp = tp_flight * tp_flight * (3.0 - 2.0 * tp_flight);
                        let tx = jump.from_x + (jump.to_x - jump.from_x) * tp;
                        let ty = jump.from_y + (jump.to_y - jump.from_y) * tp
                            - arc_h * 4.0 * tp * (1.0 - tp);
                        let bead_r = (jump.cell_size * (0.075 - idx as f32 * 0.022)).max(2.0);
                        let bead_alpha = (1.0 - lag / 0.28).clamp(0.0, 1.0);

                        draw_circle(
                            tx,
                            ty,
                            bead_r * 1.5,
                            Color::new(0.0, 0.9, 0.46, bead_alpha * 0.35),
                        );
                        draw_circle(tx, ty, bead_r, Color::new(0.0, 0.9, 0.46, bead_alpha * 0.9));
                        draw_circle(
                            tx,
                            ty,
                            bead_r * 0.55,
                            Color::new(0.41, 0.94, 0.68, bead_alpha),
                        );
                        draw_circle(
                            tx - bead_r * 0.3,
                            ty - bead_r * 0.3,
                            (bead_r * 0.3).max(1.0),
                            Color::new(1.0, 1.0, 1.0, bead_alpha * 0.95),
                        );
                    }
                }

                // Main fluid teardrop blob (composite overlapping gelatinous discs)
                let head_pos = (
                    drop_x + dir_x * (base_r * 0.35 * stretch),
                    drop_y + dir_y * (base_r * 0.35 * stretch),
                );
                let body_pos = (drop_x, drop_y);
                let tail_pos = (
                    drop_x - dir_x * (base_r * 0.55 * stretch),
                    drop_y - dir_y * (base_r * 0.55 * stretch),
                );

                let blob_parts = [
                    (tail_pos, base_r * 0.65 * squash),
                    (body_pos, base_r * squash),
                    (head_pos, base_r * 0.95 * squash),
                ];

                // Outer soft bioluminescent slime glow
                for &(pos, r) in &blob_parts {
                    draw_circle(pos.0, pos.1, r * 1.55, Color::from_rgba(0, 230, 118, 55));
                }
                // Translucent gel mantle
                for &(pos, r) in &blob_parts {
                    draw_circle(pos.0, pos.1, r * 1.25, Color::from_rgba(0, 200, 100, 140));
                }
                // Viscous saturated emerald body
                for &(pos, r) in &blob_parts {
                    draw_circle(pos.0, pos.1, r, Color::from_rgba(0, 230, 118, 255));
                }
                // Bright cytoplasmic core
                for &(pos, r) in &blob_parts {
                    draw_circle(pos.0, pos.1, r * 0.6, Color::from_rgba(105, 240, 174, 255));
                }

                // Glossy specular reflection highlights (wet liquid sheen)
                let glint_x = head_pos.0 - base_r * 0.32;
                let glint_y = head_pos.1 - base_r * 0.32;
                draw_circle(
                    glint_x,
                    glint_y,
                    (base_r * 0.30).max(2.0),
                    Color::from_rgba(255, 255, 255, 245),
                );
                draw_circle(
                    glint_x + base_r * 0.22,
                    glint_y - base_r * 0.08,
                    (base_r * 0.15).max(1.2),
                    Color::from_rgba(255, 255, 255, 190),
                );
                // Lower rim bounce light
                draw_circle(
                    body_pos.0 + base_r * 0.30,
                    body_pos.1 + base_r * 0.30,
                    base_r * 0.22,
                    Color::from_rgba(174, 234, 0, 130),
                );
            } else {
                // Landing splat phase (pancake ripple & splash spread)
                let s = (progress - 0.65) / 0.35;
                let splat_r = jump.cell_size * (0.22 + 0.45 * s);
                let splat_alpha = ((1.0 - s) * 0.95).clamp(0.0, 1.0);

                draw_circle_lines(
                    jump.to_x,
                    jump.to_y,
                    splat_r,
                    (3.5 * (1.0 - s) * scale).max(1.0),
                    Color::new(0.0, 0.9, 0.46, splat_alpha),
                );
                if s < 0.6 {
                    let inner_r = splat_r * 0.6;
                    draw_circle_lines(
                        jump.to_x,
                        jump.to_y,
                        inner_r,
                        (2.5 * (1.0 - s / 0.6) * scale).max(1.0),
                        Color::new(0.41, 0.94, 0.68, splat_alpha),
                    );
                }
            }
        }

        // 9b. Draw Wet Splash Splatter Beads & Surface Slime Puddle
        for splash in &self.wet_splashes {
            let prog = (1.0 - (splash.life / splash.max_life)).clamp(0.0, 1.0);
            let alpha = (splash.life / splash.max_life).clamp(0.0, 1.0);

            // Expanding fluid puddle on tile surface
            let puddle_r = (splash.cell_size * (0.15 + 0.25 * prog)).max(1.0);
            draw_circle(
                splash.cx,
                splash.cy,
                puddle_r * 1.3,
                Color::new(0.0, 0.9, 0.46, alpha * 0.25),
            );
            draw_circle(
                splash.cx,
                splash.cy,
                puddle_r,
                Color::new(0.41, 0.94, 0.68, alpha * 0.4),
            );

            for bead in &splash.beads {
                let bead_prog = (1.0 - (bead.life / bead.max_life)).clamp(0.0, 1.0);
                let alpha = (bead.life / bead.max_life).clamp(0.0, 1.0);
                let r = (bead.radius * (1.0 - bead_prog * 0.5) * scale).max(1.5);
                let col = Color::new(bead.color.r, bead.color.g, bead.color.b, alpha);

                draw_circle(
                    bead.x,
                    bead.y,
                    r * 1.4,
                    Color::new(0.0, 0.9, 0.46, alpha * 0.35),
                );
                draw_circle(bead.x, bead.y, r, col);
                draw_circle(
                    bead.x - r * 0.3,
                    bead.y - r * 0.3,
                    (r * 0.35).max(1.0),
                    Color::new(1.0, 1.0, 1.0, alpha * 0.9),
                );
            }
        }

        // 9c. Shockwaves
        for sw in &self.shockwaves {
            let color = Color::new(sw.color.r, sw.color.g, sw.color.b, sw.alpha.clamp(0.0, 1.0));
            draw_circle_lines(sw.cx, sw.cy, sw.radius, 4.0 * scale, color);
        }

        // 9d. Particle Bursts, Firework Sparks & Spores
        for p in &self.particles {
            let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
            let color = Color::new(p.color.r, p.color.g, p.color.b, alpha);
            if p.sparkle {
                draw_sparkle(p.x, p.y, p.radius * 1.45, color);
            } else {
                draw_circle(p.x, p.y, p.radius, color);
            }
        }

        // Switch back to screen camera
        set_default_camera();

        // Draw rendered target texture clipped smoothly at viewport bounds
        draw_texture_ex(
            &render_texture,
            viewport_x,
            viewport_y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(viewport_w, viewport_h)),
                flip_y: true,
                ..Default::default()
            },
        );

        sound_trigger
    }

    fn try_toggle_wall(
        &mut self,
        state: &mut GameState,
        edge: Edge,
        gx: f32,
        gy: f32,
        cell_size: f32,
        suppress_hover_on_remove: bool,
    ) -> Option<SoundTrigger> {
        let (wx, wy) = edge_midpoint(edge, gx, gy, cell_size);
        if state.placed_walls_this_turn.contains(&edge) {
            if state.remove_placed_wall(edge) {
                if suppress_hover_on_remove {
                    self.hovered_edge = None;
                    self.suppressed_hover_edge = Some(edge);
                }
                self.spawn_shockwave(wx, wy, FESTIVE_RUBY, cell_size * 1.1);
                self.spawn_burst(wx, wy, CHAMPAGNE_GOLD, 20, true);
                return Some(SoundTrigger::WallPlace);
            }
            None
        } else if state.walls_left > 0 && state.try_place_wall(edge) {
            self.spawn_shockwave(wx, wy, ICE_CYAN, cell_size * 0.9);
            self.spawn_burst(wx, wy, CHAMPAGNE_SOFT, 16, true);
            Some(SoundTrigger::WallPlace)
        } else {
            Some(SoundTrigger::InvalidMove)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_edge_highlight(
        &self,
        edge: Edge,
        gx: f32,
        gy: f32,
        cell_w: f32,
        cell_h: f32,
        color: Color,
        scale: f32,
    ) {
        match edge {
            Edge::Horizontal { r, c } => {
                let wx = gx + c as f32 * cell_w;
                let wy = gy + r as f32 * cell_h;
                draw_line(wx, wy, wx + cell_w, wy, 8.0 * scale, color);
            }
            Edge::Vertical { r, c } => {
                let wx = gx + c as f32 * cell_w;
                let wy = gy + r as f32 * cell_h;
                draw_line(wx, wy, wx, wy + cell_h, 8.0 * scale, color);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_modal(
        &mut self,
        state: &mut GameState,
        screen_w: f32,
        screen_h: f32,
        scale: f32,
        left_pressed: bool,
        right_pressed: bool,
        action_pressed: bool,
    ) -> Option<SoundTrigger> {
        let mut sound_trigger = None;

        let is_win = state.phase == GamePhase::Victory;
        let is_last_level = state.current_level_idx + 1 >= state.levels.len();
        let is_congrats = is_win && is_last_level;

        // Modal D-pad button navigation
        if left_pressed && self.modal_selected_button != 0 {
            self.modal_selected_button = 0;
            sound_trigger = Some(SoundTrigger::BiomassTick);
        } else if right_pressed && self.modal_selected_button != 1 {
            self.modal_selected_button = 1;
            sound_trigger = Some(SoundTrigger::BiomassTick);
        }

        // Dark Translucent Backdrop
        draw_rectangle(0.0, 0.0, screen_w, screen_h, Color::from_rgba(0, 0, 0, 190));

        // Manage and trigger celebratory confetti on every level victory
        if is_congrats {
            if !self.celebration_spawned {
                self.celebration_spawned = true;
                self.spawn_confetti_burst(screen_w * 0.25, screen_h * 0.75, 45, scale);
                self.spawn_confetti_burst(screen_w * 0.75, screen_h * 0.75, 45, scale);
                self.spawn_confetti_burst(screen_w * 0.50, screen_h * 0.50, 30, scale);
            } else if self.confetti.len() < 160 {
                self.spawn_confetti_rain(screen_w, scale, 2);
            }
        } else if is_win && !self.celebration_spawned {
            self.celebration_spawned = true;
            self.spawn_confetti_burst(screen_w * 0.30, screen_h * 0.65, 32, scale);
            self.spawn_confetti_burst(screen_w * 0.70, screen_h * 0.65, 32, scale);
        }

        // Draw ambient celebration confetti
        self.draw_confetti();

        let card_w = if is_congrats {
            (460.0 * scale).min(screen_w * 0.94)
        } else {
            (420.0 * scale).min(screen_w * 0.92)
        };
        let card_h = if is_congrats {
            (290.0 * scale).min(screen_h * 0.88)
        } else {
            (260.0 * scale).min(screen_h * 0.85)
        };
        let card_x = (screen_w - card_w) / 2.0;
        let card_y = (screen_h - card_h) / 2.0;

        let t = get_time() as f32;
        let border_color = if is_congrats {
            let pulse = (t * 3.5).sin() * 0.5 + 0.5;
            Color::from_rgba(
                (255.0 * pulse + 16.0 * (1.0 - pulse)) as u8,
                (212.0 * pulse + 224.0 * (1.0 - pulse)) as u8,
                (102.0 * pulse + 132.0 * (1.0 - pulse)) as u8,
                255,
            )
        } else if is_win {
            CHAMPAGNE_GOLD
        } else {
            FESTIVE_RUBY
        };

        // Midnight Card Body
        draw_rectangle(card_x, card_y, card_w, card_h, MIDNIGHT_PANEL_DARK);
        draw_rectangle_lines(card_x, card_y, card_w, card_h, 3.5 * scale, border_color);

        if is_win {
            let corners = [
                (card_x, card_y),
                (card_x + card_w, card_y),
                (card_x, card_y + card_h),
                (card_x + card_w, card_y + card_h),
            ];
            for (i, &(cx, cy)) in corners.iter().enumerate() {
                let tw = (t * 3.2 + i as f32 * 1.4).sin() * 0.5 + 0.5;
                draw_sparkle(
                    cx,
                    cy,
                    (7.0 + 4.0 * tw) * scale,
                    Color::new(
                        CHAMPAGNE_GOLD.r,
                        CHAMPAGNE_GOLD.g,
                        CHAMPAGNE_GOLD.b,
                        0.6 + 0.4 * tw,
                    ),
                );
            }
        }

        let title = if is_congrats {
            &state.locales.modal.congratulations
        } else if is_win {
            &state.locales.modal.containment_complete
        } else {
            &state.locales.modal.containment_breached
        };
        let title_size = if is_congrats {
            26.0 * scale
        } else {
            24.0 * scale
        };
        let title_color = if is_congrats {
            Color::from_rgba(255, 215, 0, 255)
        } else {
            border_color
        };
        let card_center_x = card_x + card_w / 2.0;
        let text_max_w = card_w - 20.0 * scale;
        self.draw_centered_fitted_text(
            title,
            card_center_x,
            card_y + 42.0 * scale,
            text_max_w,
            title_size,
            title_color,
        );

        if is_congrats {
            self.draw_centered_fitted_text(
                &state.locales.modal.all_sectors_contained,
                card_center_x,
                card_y + 70.0 * scale,
                text_max_w,
                16.0 * scale,
                Color::from_rgba(0, 230, 118, 255),
            );

            let stars_str = star_rating_str(state.star_rating);
            let star_dim = self.measure_text_str(stars_str, 32.0 * scale);
            let star_x = card_center_x - star_dim.width / 2.0;
            let star_y = card_y + 112.0 * scale;
            self.draw_text_str(stars_str, star_x, star_y, 32.0 * scale, CHAMPAGNE_GOLD);
            let tw = (t * 4.0).sin() * 0.5 + 0.5;
            draw_flanking_sparkles(
                star_x - 18.0 * scale,
                star_x + star_dim.width + 18.0 * scale,
                star_y - 10.0 * scale,
                scale,
                tw,
                CHAMPAGNE_SOFT,
            );

            let msg = state
                .locales
                .modal
                .format_facility_secured(state.turn_number);
            self.draw_centered_fitted_text(
                &msg,
                card_center_x,
                card_y + 155.0 * scale,
                text_max_w,
                15.0 * scale,
                WHITE,
            );

            self.draw_centered_fitted_text(
                &state.locales.modal.all_threats_neutralized,
                card_center_x,
                card_y + 180.0 * scale,
                text_max_w,
                14.0 * scale,
                Color::from_rgba(148, 163, 184, 255),
            );
        } else if is_win {
            let stars_str = star_rating_str(state.star_rating);
            let star_dim = self.measure_text_str(stars_str, 32.0 * scale);
            let star_x = card_center_x - star_dim.width / 2.0;
            let star_y = card_y + 90.0 * scale;
            self.draw_text_str(stars_str, star_x, star_y, 32.0 * scale, CHAMPAGNE_GOLD);
            let tw = (t * 4.0).sin() * 0.5 + 0.5;
            draw_flanking_sparkles(
                star_x - 18.0 * scale,
                star_x + star_dim.width + 18.0 * scale,
                star_y - 10.0 * scale,
                scale,
                tw,
                CHAMPAGNE_SOFT,
            );

            let msg = state.locales.modal.format_sector_cleared(state.turn_number);
            self.draw_centered_fitted_text(
                &msg,
                card_center_x,
                card_y + 135.0 * scale,
                text_max_w,
                16.0 * scale,
                WHITE,
            );
        } else {
            self.draw_centered_fitted_text(
                &state.locales.modal.defeat_reason,
                card_center_x,
                card_y + 115.0 * scale,
                text_max_w,
                15.0 * scale,
                Color::from_rgba(226, 232, 240, 255),
            );
        }

        let btn_w = (140.0 * scale).min(card_w * 0.44);
        let btn_h = 36.0 * scale;
        let btn_y = card_y + card_h - 52.0 * scale;

        let mouse_pos = mouse_position();
        let clicked = is_mouse_button_released(MouseButton::Left);

        let retry_rect = Rect::new(card_x + 20.0 * scale, btn_y, btn_w, btn_h);
        let retry_label = if is_congrats {
            &state.locales.modal.replay_level
        } else {
            &state.locales.modal.retry_level
        };
        let is_retry_focused = self.tv_mode && self.modal_selected_button == 0;
        self.draw_button(
            retry_label,
            retry_rect,
            mouse_pos,
            15.0 * scale,
            is_retry_focused,
        );
        if (clicked && retry_rect.contains(mouse_pos.into()))
            || (action_pressed && is_retry_focused)
        {
            state.reset_level();
            self.confetti.clear();
            self.selected_edge = None;
            sound_trigger = Some(SoundTrigger::ButtonClick);
        }

        let next_rect = Rect::new(card_x + card_w - btn_w - 20.0 * scale, btn_y, btn_w, btn_h);
        let is_next_focused = self.tv_mode && self.modal_selected_button == 1;
        if is_congrats {
            self.draw_button(
                &state.locales.modal.start_from_first,
                next_rect,
                mouse_pos,
                15.0 * scale,
                is_next_focused,
            );
            if (clicked && next_rect.contains(mouse_pos.into()))
                || (action_pressed && is_next_focused)
            {
                state.load_level(0);
                self.confetti.clear();
                self.selected_edge = None;
                sound_trigger = Some(SoundTrigger::ButtonClick);
            }
        } else if is_win {
            self.draw_button(
                &state.locales.modal.next_level,
                next_rect,
                mouse_pos,
                15.0 * scale,
                is_next_focused,
            );
            if (clicked && next_rect.contains(mouse_pos.into()))
                || (action_pressed && is_next_focused)
            {
                state.load_level(state.current_level_idx + 1);
                self.confetti.clear();
                self.selected_edge = None;
                sound_trigger = Some(SoundTrigger::ButtonClick);
            }
        } else {
            self.draw_button(
                &state.locales.modal.skip_level,
                next_rect,
                mouse_pos,
                15.0 * scale,
                is_next_focused,
            );
            if (clicked && next_rect.contains(mouse_pos.into()))
                || (action_pressed && is_next_focused)
            {
                if state.current_level_idx + 1 < state.levels.len() {
                    state.load_level(state.current_level_idx + 1);
                } else {
                    state.reset_level();
                }
                self.confetti.clear();
                self.selected_edge = None;
                sound_trigger = Some(SoundTrigger::ButtonClick);
            }
        }

        sound_trigger
    }
}
