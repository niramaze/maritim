// ECDIS-artige Nachtdarstellung der Seekarte:
// Helligkeit umkehren und stark dimmen, Farbton behalten
// (weisses Wasser -> fast schwarz, schwarze Schrift -> hellgrau, rote Tonnen bleiben rot).

#import bevy_sprite::mesh2d_vertex_output::VertexOutput

@group(2) @binding(0) var source_texture: texture_2d<f32>;
@group(2) @binding(1) var source_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let lin = textureSample(source_texture, source_sampler, in.uv).rgb;
    // in sRGB rechnen (wie das Auge die Helligkeit sieht)
    let s = pow(max(lin, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    let l = dot(s, vec3<f32>(0.299, 0.587, 0.114));
    let m = max(max(s.r, s.g), max(s.b, 0.001));
    let hue = s / m;
    let l2 = (1.0 - l) * 0.5;
    let out_srgb = clamp(hue * l2 * 1.2, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(pow(out_srgb, vec3<f32>(2.2)), 1.0);
}
