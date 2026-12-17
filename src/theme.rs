use eframe::egui::Color32;

pub struct S5Palette;

impl S5Palette {
    // Deep matte black/charcoal instrument housing
    pub const HOUSING_BG: Color32 = Color32::from_rgb(0x0E, 0x0F, 0x12);
    pub const DIAL_FACE: Color32 = Color32::from_rgb(0x13, 0x15, 0x19);
    pub const DIAL_INNER_RING: Color32 = Color32::from_rgb(0x21, 0x24, 0x2B);
    pub const BEZEL_RING: Color32 = Color32::from_rgb(0x2C, 0x30, 0x38);
    pub const BEZEL_INNER: Color32 = Color32::from_rgb(0x07, 0x08, 0x0A);

    // S5 illumination
    pub const MAJOR_TICK: Color32 = Color32::from_rgb(0xF2, 0xF4, 0xF7);
    pub const SUB_LABEL: Color32 = Color32::from_rgb(0xB4, 0xBC, 0xC8);
    pub const AMBER_GLOW: Color32 = Color32::from_rgb(0xFF, 0x73, 0x0F);
    pub const REDLINE: Color32 = Color32::from_rgb(0xEB, 0x23, 0x1E);

    // Idiot lights & mechanical odometer drums
    pub const LIGHT_OFF_BG: Color32 = Color32::from_rgb(0x18, 0x1A, 0x1F);
    pub const LIGHT_OFF_TXT: Color32 = Color32::from_rgb(0x3D, 0x42, 0x4B);
    pub const ODO_BG: Color32 = Color32::from_rgb(0x06, 0x07, 0x09);
    pub const ODO_DRUM_SEP: Color32 = Color32::from_rgb(0x1C, 0x1F, 0x25);
}

/// Spring integrator for smooth analog needle movement.
pub struct SpringNeedle {
    pub value: f32,
    velocity: f32,
}

impl SpringNeedle {
    pub fn new(initial: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
        }
    }

    pub fn update(&mut self, target: f32, dt: f32) {
        let stiffness = 145.0;
        let damping = 18.5;
        let dt = dt.clamp(0.001, 0.05);

        let accel = (target - self.value) * stiffness - self.velocity * damping;
        self.velocity += accel * dt;
        self.value += self.velocity * dt;
        self.value = self.value.clamp(0.0, 1.05);
    }

    pub fn snap(&mut self, val: f32) {
        self.value = val;
        self.velocity = 0.0;
    }
}
