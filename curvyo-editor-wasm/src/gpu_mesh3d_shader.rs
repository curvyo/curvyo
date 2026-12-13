//! The WGSL source of the CNC 3D preview panel (`specs/0161-cnc-output` criteria 116, 119,
//! `adrs.md` CN47; `specs/aavx-cnc-3d-preview-panel` PV3: the closed board). Compiled on every target so the host tests can validate it for WebGL 2 (GLSL ES 3.00);
//! only `gpu_mesh3d.rs` (wasm32) builds pipelines from it.
//!
//! `cell_z` and `vs_surface` read the atlas as `curvyo-cnc-core`'s `height_map/levels.rs`
//! (`vertex_cell`, `atlas_texel`) computes it; a change to one changes the other.

/// The 3D view's shader: group 0 the scene uniform and the height map's atlas.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) const MESH3D_SHADER: &str = r"
struct Scene {
    view_projection: mat4x4<f32>,
    // Toward the light, xyz.
    light: vec4<f32>,
    uncut: vec4<f32>,
    shallow: vec4<f32>,
    deep: vec4<f32>,
    tool: vec4<f32>,
    // The grid's columns, rows and tiles across.
    grid: vec4<u32>,
    // The cell side in mm, the deepest cell in mm (< 0), screen px per mm.
    params: vec4<f32>,
    // The grid's front-left corner in work mm, the board's underside in mm, 1 when cells off
    // the stock are left out of the top.
    board: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var atlas: texture_2d_array<f32>;

const TILE: u32 = 64u;
const ATLAS_TILES: u32 = 32u;
const AMBIENT: f32 = 0.55;
const DIFFUSE: f32 = 0.45;
const STEPS: f32 = 32.0;
const CUT_MM: f32 = 0.0005;
// At or above this an atlas cell lies off the stock (`OFF_STOCK` of `levels.rs`).
const OFF: f32 = 1.0e8;

// What the atlas holds for cell (col, row): its tile's slot in the atlas, then the cell within
// the tile.
fn cell_raw(col: u32, row: u32) -> f32 {
    let tile = (row / TILE) * scene.grid.z + col / TILE;
    let per_layer = ATLAS_TILES * ATLAS_TILES;
    let slot = tile % per_layer;
    let x = (slot % ATLAS_TILES) * TILE + col % TILE;
    let y = (slot / ATLAS_TILES) * TILE + row % TILE;
    return textureLoad(atlas, vec2<i32>(i32(x), i32(y)), i32(tile / per_layer), 0).r;
}

// The Z of cell (col, row); `fallback` off the stock.
fn cell_z_or(col: u32, row: u32, fallback: f32) -> f32 {
    let raw = cell_raw(col, row);
    return select(raw, fallback, raw >= OFF);
}

// The Z of cell (col, row); the board's underside off the stock.
fn cell_z(col: u32, row: u32) -> f32 {
    return cell_z_or(col, row, scene.board.z);
}

// Whether cell (col, row), clamped to the grid, holds material.
fn cell_on(col: u32, row: u32) -> bool {
    return cell_raw(min(col, scene.grid.x - 1u), min(row, scene.grid.y - 1u)) < OFF;
}

fn shade(normal: vec3<f32>) -> f32 {
    return AMBIENT + DIFFUSE * max(dot(normalize(normal), normalize(scene.light.xyz)), 0.0);
}

struct SurfaceOut {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) z: f32,
    // Lattice units from cell (0, 0)'s centre.
    @location(2) lattice: vec2<f32>,
};

// Vertex `index` of tile `instance.x` at stride `instance.y`: row by row from the tile's
// front-left cell, the last one on the next tile's first column and row, clamped to the grid.
@vertex
fn vs_surface(@builtin(vertex_index) index: u32, @location(0) instance: vec2<u32>) -> SurfaceOut {
    let tile = instance.x;
    let stride = instance.y;
    let side = TILE / stride + 1u;
    let i = index % side;
    let j = index / side;
    let last_col = scene.grid.x - 1u;
    let last_row = scene.grid.y - 1u;
    let col = min((tile % scene.grid.z) * TILE + i * stride, last_col);
    let row = min((tile / scene.grid.z) * TILE + j * stride, last_row);
    let z = cell_z(col, row);
    let cell = scene.params.x;
    // The normal from the neighbours one stride away (a flat tile's quad is flat).
    let reach = min(stride, 4u);
    let left = select(col - reach, 0u, col < reach);
    let right = min(col + reach, last_col);
    let down = select(row - reach, 0u, row < reach);
    let up = min(row + reach, last_row);
    let dx = max(f32(right - left), 1.0) * cell;
    let dy = max(f32(up - down), 1.0) * cell;
    // A neighbour off the stock reads as this cell, so the board's edge is lit as its top.
    let gx = (cell_z_or(right, row, z) - cell_z_or(left, row, z)) / dx;
    let gy = (cell_z_or(col, up, z) - cell_z_or(col, down, z)) / dy;
    var out: SurfaceOut;
    let at = vec3<f32>(
        scene.board.x + (f32(col) + 0.5) * cell,
        scene.board.y + (f32(row) + 0.5) * cell,
        z,
    );
    out.position = scene.view_projection * vec4<f32>(at, 1.0);
    out.normal = vec3<f32>(-gx, -gy, 1.0);
    out.z = z;
    out.lattice = vec2<f32>(f32(col), f32(row));
    return out;
}

// The 2D map's colours (`ux-notes.md` 24.2): uncut, else the ramp step of the depth. With a
// stock, a quad that reads a cell off it is not drawn: the walls close the board there (PV3).
@fragment
fn fs_surface(input: SurfaceOut) -> @location(0) vec4<f32> {
    if scene.board.w > 0.5 {
        let q = vec2<u32>(max(floor(input.lattice), vec2<f32>(0.0)));
        if !(cell_on(q.x, q.y) && cell_on(q.x + 1u, q.y) && cell_on(q.x, q.y + 1u)
            && cell_on(q.x + 1u, q.y + 1u)) {
            discard;
        }
    }
    var colour = scene.uncut;
    if input.z <= -CUT_MM {
        let f = clamp(input.z / min(scene.params.y, -CUT_MM), 0.0, 1.0);
        let k = min(floor(f * STEPS), STEPS) / STEPS;
        colour = mix(scene.shallow, scene.deep, k);
    }
    return vec4<f32>(colour.rgb * shade(input.normal), 1.0);
}

struct WallOut {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
};

// A wall's corner: lattice vertex `at`, its top (`top` 1) on the vertex's cell and never below
// the underside, else the underside; uncut ground lit from `out_dir` (PV3).
@vertex
fn vs_wall(@location(0) at: vec2<f32>, @location(1) top: f32, @location(2) out_dir: vec2<f32>) -> WallOut {
    let cell = scene.params.x;
    let col = min(u32(at.x), scene.grid.x - 1u);
    let row = min(u32(at.y), scene.grid.y - 1u);
    let bottom = scene.board.z;
    let z = select(bottom, max(cell_z(col, row), bottom), top > 0.5);
    let p = vec3<f32>(
        scene.board.x + (f32(col) + 0.5) * cell,
        scene.board.y + (f32(row) + 0.5) * cell,
        z,
    );
    var out: WallOut;
    out.position = scene.view_projection * vec4<f32>(p, 1.0);
    out.normal = vec3<f32>(out_dir, 0.0);
    return out;
}

@fragment
fn fs_wall(input: WallOut) -> @location(0) vec4<f32> {
    return vec4<f32>(scene.uncut.rgb * shade(input.normal), 1.0);
}

struct LineOut {
    @builtin(position) position: vec4<f32>,
    @location(0) dash: f32,
    @location(1) colour: vec4<f32>,
};

// A toolpath line, pulled slightly toward the eye so lines in grooves show over the surface.
@vertex
fn vs_line(@location(0) at: vec3<f32>, @location(1) dash: f32, @location(2) colour: vec4<f32>) -> LineOut {
    var out: LineOut;
    let clip = scene.view_projection * vec4<f32>(at, 1.0);
    out.position = vec4<f32>(clip.xy, clip.z - 0.0005 * clip.w, clip.w);
    out.dash = dash;
    out.colour = colour;
    return out;
}

// Rapids dashed 4 on 3 screen px at the target's depth; cutting moves (dash < 0) solid.
@fragment
fn fs_line(input: LineOut) -> @location(0) vec4<f32> {
    if input.dash >= 0.0 {
        let px = input.dash * scene.params.z;
        if px - 7.0 * floor(px / 7.0) > 4.0 {
            discard;
        }
    }
    return input.colour;
}

struct ToolOut {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
};

@vertex
fn vs_tool(@location(0) at: vec3<f32>, @location(1) normal: vec3<f32>) -> ToolOut {
    var out: ToolOut;
    out.position = scene.view_projection * vec4<f32>(at, 1.0);
    out.normal = normal;
    return out;
}

@fragment
fn fs_tool(input: ToolOut) -> @location(0) vec4<f32> {
    return vec4<f32>(scene.tool.rgb * shade(input.normal), 1.0);
}
";

#[cfg(test)]
mod tests {
    use super::MESH3D_SHADER;

    /// The shader parses, validates and translates to GLSL ES 3.00 (WebGL 2) for every entry
    /// point: a WGSL error would otherwise show only in the browser.
    #[test]
    fn c119_the_3d_shader_compiles_for_webgl2() {
        let module = naga::front::wgsl::parse_str(MESH3D_SHADER).expect("parses");
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("validates");
        for (stage, entry) in [
            (naga::ShaderStage::Vertex, "vs_surface"),
            (naga::ShaderStage::Fragment, "fs_surface"),
            (naga::ShaderStage::Vertex, "vs_line"),
            (naga::ShaderStage::Fragment, "fs_line"),
            (naga::ShaderStage::Vertex, "vs_tool"),
            (naga::ShaderStage::Fragment, "fs_tool"),
            (naga::ShaderStage::Vertex, "vs_wall"),
            (naga::ShaderStage::Fragment, "fs_wall"),
        ] {
            let options = naga::back::glsl::Options {
                version: naga::back::glsl::Version::Embedded {
                    version: 300,
                    is_webgl: true,
                },
                ..naga::back::glsl::Options::default()
            };
            let pipeline = naga::back::glsl::PipelineOptions {
                shader_stage: stage,
                entry_point: entry.to_owned(),
                multiview: None,
            };
            let mut out = String::new();
            let mut writer = naga::back::glsl::Writer::new(
                &mut out,
                &module,
                &info,
                &options,
                &pipeline,
                naga::proc::BoundsCheckPolicies::default(),
            )
            .expect("a GLSL writer");
            writer.write().unwrap_or_else(|e| panic!("{entry}: {e}"));
            assert!(out.contains("void main"), "{entry}");
        }
    }
}
