// Fond parallax : toutes les couches dans un tableau de textures, composées du fond au premier plan.
struct Params {
    scale: vec2<f32>,
    count: u32,
    pad: u32,
    shift: array<vec4<f32>, 8>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var layers: texture_2d_array<f32>;
@group(0) @binding(2) var samp: sampler;

// Un seul triangle qui couvre tout l'écran.
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    var out = vec3<f32>(0.0);
    for (var i = 0u; i < params.count; i++) {
        let uv = p.xy * params.scale + params.shift[i].xy;
        let c = textureSampleLevel(layers, samp, uv, i, 0.0);
        out = c.rgb * c.a + out * (1.0 - c.a);
    }
    return vec4<f32>(out, 1.0);
}
