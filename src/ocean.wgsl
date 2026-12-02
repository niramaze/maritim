// Wassershader: FFT-Wellen (3 Kaskaden) auf dem PBR-Material von Bevy.
// Vertex: Gitter mit Verschiebungstexturen bewegen. Fragment: Normale pro Pixel, Schaum,
// Lichtstreuung in den Kaemmen, Flachwasserfarbe, Kielwasser, Bootsmaske.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    mesh_functions,
    view_transformations::position_world_to_clip,
    mesh_view_bindings as view_bindings,
}

struct OceanParams {
    sizes: vec4<f32>,
    grid: vec4<f32>,
    grid_dims: vec4<f32>,
    wake_rect: vec4<f32>,
    hull: vec4<f32>,
    hull_size: vec4<f32>,
    deep: vec4<f32>,
    shallow: vec4<f32>,
    sss: vec4<f32>,
    wind: vec4<f32>,
    refl_vp: mat4x4<f32>,
    refl_info: vec4<f32>,
    hull_fwd: vec4<f32>,
    hull_up: vec4<f32>,
}

@group(2) @binding(100) var<uniform> ocean: OceanParams;
@group(2) @binding(101) var disp0: texture_2d<f32>;
@group(2) @binding(102) var samp: sampler;
@group(2) @binding(103) var disp1: texture_2d<f32>;
@group(2) @binding(104) var disp2: texture_2d<f32>;
@group(2) @binding(105) var der0: texture_2d<f32>;
@group(2) @binding(106) var der1: texture_2d<f32>;
@group(2) @binding(107) var der2: texture_2d<f32>;
@group(2) @binding(108) var wake_tex: texture_2d<f32>;
@group(2) @binding(109) var wake_samp: sampler;
@group(2) @binding(110) var depth_tex: texture_2d<f32>;
@group(2) @binding(111) var refl_tex: texture_2d<f32>;
@group(2) @binding(112) var refl_samp: sampler;

const HALF_TEXEL: f32 = 0.00390625; // 0.5 / 128: Texel i liegt bei i * L / N (wie in der Physik)

// Tiefe (x) und Wasserspiegel (y) aus dem Raster der Region, bilinear
fn grid_sample(p: vec2<f32>) -> vec2<f32> {
    if ocean.grid.w < 0.5 {
        return vec2<f32>(100.0, 0.0);
    }
    let dims = ocean.grid_dims.xy;
    let g = clamp((p - ocean.grid.xy) / ocean.grid.z, vec2<f32>(0.0), dims - vec2<f32>(1.001));
    let i = vec2<i32>(floor(g));
    let f = fract(g);
    let a = textureLoad(depth_tex, i, 0).xy;
    let b = textureLoad(depth_tex, i + vec2<i32>(1, 0), 0).xy;
    let c = textureLoad(depth_tex, i + vec2<i32>(0, 1), 0).xy;
    let d = textureLoad(depth_tex, i + vec2<i32>(1, 1), 0).xy;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Wellen werden im Flachwasser kleiner (wie coast::wave_factor)
fn hs_total() -> f32 {
    return ocean.grid_dims.z;
}

fn wave_factor(depth: f32) -> f32 {
    return smoothstep(0.3, 6.0, depth);
}

// Kleine Kaskaden in der Ferne ausblenden (sonst flimmert das Gitter)
fn cascade_fade(dist: f32) -> vec3<f32> {
    return vec3<f32>(1.0, 1.0 - smoothstep(1500.0, 4000.0, dist), 1.0 - smoothstep(150.0, 600.0, dist));
}

fn wake_uv(p: vec2<f32>) -> vec2<f32> {
    return (p - ocean.wake_rect.xy) / ocean.wake_rect.z;
}

fn in_wake(uv: vec2<f32>) -> bool {
    return ocean.wake_rect.w > 0.5 && all(uv > vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0));
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let base = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    let p = base.xz;
    let cam = view_bindings::view.world_position;
    let dist = length(p - cam.xz);
    let g = grid_sample(p);
    let wf = wave_factor(g.x);
    let fade = cascade_fade(dist);
    var d = textureSampleLevel(disp0, samp, p / ocean.sizes.x + HALF_TEXEL, 0.0).xyz * fade.x;
    d += textureSampleLevel(disp1, samp, p / ocean.sizes.y + HALF_TEXEL, 0.0).xyz * fade.y;
    d += textureSampleLevel(disp2, samp, p / ocean.sizes.z + HALF_TEXEL, 0.0).xyz * fade.z;
    d *= wf;
    let wuv = wake_uv(p);
    if in_wake(wuv) {
        d.y += textureSampleLevel(wake_tex, wake_samp, wuv, 0.0).x;
    }
    let wp = vec4<f32>(p.x + d.x, g.y + d.y, p.y + d.z, 1.0);
    out.world_position = wp;
    out.position = position_world_to_clip(wp.xyz);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
#ifdef VERTEX_UVS_A
    // unverschobene Lage fuer die Texturen im Fragment-Shader
    out.uv = p;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
#ifdef VERTEX_COLORS
    out.color = vec4<f32>(1.0);
#endif
    return out;
}

// Liegt der Punkt im Innenraum des eigenen Bootes? In Bootskoordinaten gerechnet (Stampfen und
// Rollen zaehlen mit): Umriss wie boat.rs, nur zwischen Cockpitboden und Oberkante Bordwand.
fn inside_hull(p: vec3<f32>) -> bool {
    if ocean.hull_size.z < 0.5 {
        return false;
    }
    let rel = p - ocean.hull.xyz;
    let ly = dot(rel, ocean.hull_up.xyz);
    if ly < ocean.hull_size.w || ly > ocean.hull_up.w {
        return false;
    }
    let lz = dot(rel, ocean.hull_fwd.xyz);
    let lx = dot(rel, cross(ocean.hull_fwd.xyz, ocean.hull_up.xyz));
    let hl = ocean.hull_size.x;
    if abs(lz) > hl {
        return false;
    }
    let t = clamp((lz / hl + 1.0) * 0.5, 0.0, 1.0);
    let bow = max((t - 0.55) / 0.45, 0.0);
    let hw = ocean.hull_size.y * sqrt(max(1.0 - bow * bow, 0.0));
    return abs(lx) < hw;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

// Zellrauschen (Worley): Abstand zum naechsten Zufallspunkt - ergibt Blasen-/Spitzenmuster
fn worley(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var d = 1.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<f32>(f32(x), f32(y));
            let r = vec2<f32>(hash(i + o), hash(i + o + 17.3));
            d = min(d, length(o + r - f));
        }
    }
    return d;
}

// Abstand zur Zellgrenze (F2 - F1): 0 auf der Grenze
fn worley_edge(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var d1 = 9.0;
    var d2 = 9.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<f32>(f32(x), f32(y));
            let d = length(o + vec2<f32>(hash(i + o), hash(i + o + 17.3)) - f);
            if d < d1 {
                d2 = d1;
                d1 = d;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    return d2 - d1;
}

// Wertrauschen 0..1 (fuer aufgebrochenen Schaum)
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let wpos = in.world_position.xyz;
    // Spiegelkamera steht unter dem Wasserspiegel: Wasser fuer sie nicht zeichnen
    if view_bindings::view.world_position.y < wpos.y - 0.5 {
        discard;
    }
    if inside_hull(wpos) {
        discard;
    }
#ifdef VERTEX_UVS_A
    let p = in.uv;
#else
    let p = wpos.xz;
#endif
    let cam = view_bindings::view.world_position;
    let dist = length(wpos - cam);
    let t = ocean.sizes.w;
    let g = grid_sample(p);
    let wf = wave_factor(g.x);

    // Normale aus den Steigungen aller Kaskaden (Mip-Stufen glaetten die Ferne)
    let u0 = p / ocean.sizes.x + HALF_TEXEL;
    let u1 = p / ocean.sizes.y + HALF_TEXEL;
    let u2 = p / ocean.sizes.z + HALF_TEXEL;
    let a0 = textureSample(der0, samp, u0);
    let a1 = textureSample(der1, samp, u1);
    let a2 = textureSample(der2, samp, u2);
    let slope = (a0.xy + a1.xy + a2.xy) * wf;
    let jac = vec2<f32>(1.0) + (a0.zw + a1.zw + a2.zw) * wf;
    var n = vec3<f32>(-slope.x / max(jac.x, 0.2), 1.0, -slope.y / max(jac.y, 0.2));

    let d0 = textureSample(disp0, samp, u0);
    let d1 = textureSample(disp1, samp, u1);
    let d2 = textureSample(disp2, samp, u2);
    let height = (d0.y + d1.y + d2.y) * wf;

    // Kielwasser: Steigung numerisch, Schaum aus der Textur
    var wake_foam = 0.0;
    var wake_bub = 0.0;
    let wuv = wake_uv(p);
    if in_wake(wuv) {
        let e = 1.0 / 512.0;
        let w = textureSample(wake_tex, wake_samp, wuv);
        let wx = textureSample(wake_tex, wake_samp, wuv + vec2<f32>(e, 0.0)).x;
        let wz = textureSample(wake_tex, wake_samp, wuv + vec2<f32>(0.0, e)).x;
        let step = ocean.wake_rect.z * e;
        n.x -= (wx - w.x) / step;
        n.z -= (wz - w.x) / step;
        wake_foam = w.y;
        wake_bub = w.z;
    }
    n = normalize(n);

    // Schaumkronen: gebrochene Kaemme (Jacobi), mit feiner Struktur aufgebrochen
    // Schaumkronen sofort aus der Gesamt-Jacobi-Determinante (Kamm schiebt sich zusammen) -
    // Schwelle so, dass die Bedeckung zur Windstaerke passt (Bft 4: ~1 %, Bft 8: ~10 %)
    let hs = ocean.grid_dims.z;
    let jtot = jac.x * jac.y;
    let thr = 0.74 + 0.016 * hs;
    let whitecap = select(0.0, 1.0 - smoothstep(thr - 0.22, thr, jtot), hs > 0.6);
    // nachlaufender Schaum der FFT (bleibt liegen und zerfaellt)
    let trail = d0.w * 0.7 + d1.w * 0.5 + d2.w * 0.2;
    var density = clamp(max(whitecap, trail * 0.8) * wf, 0.0, 1.0);
    // Uferschaum: Brandungssaum im sehr flachen Wasser, laeuft mit den Wellen
    let shore = 1.0 - smoothstep(0.05, 0.9 + hs * 0.6, g.x);
    let surf_band = 0.5 + 0.5 * sin(g.x * 9.0 - t * 1.7 + noise(p * 0.2) * 6.0);
    density = max(density, shore * clamp(surf_band * (0.35 + hs), 0.0, 0.9));
    // Struktur: in Windrichtung gestreckt, Blasen-Spitzenmuster in zwei Groessen
    let wd = normalize(ocean.wind.xy + vec2<f32>(1e-4, 0.0));
    let q = vec2<f32>(dot(p, wd) * 0.45, dot(p, vec2<f32>(-wd.y, wd.x)));
    let lace = worley(q * 1.3 + vec2<f32>(t * 0.08, 0.0)) * 0.6 + worley(q * 4.7) * 0.4;
    let streak = noise(q * vec2<f32>(0.15, 1.2) + vec2<f32>(t * 0.02, 0.0));
    // dichter Schaum deckt, duenner Schaum zerfaellt zu Spitzen und Streifen
    // Schaumgewebe: Faeden zwischen den Blasen in drei Groessen (grob -> handbreit); die feinen
    // Stufen verschwinden mit der Entfernung im Mittelwert (sonst Flimmern)
    let near1 = 1.0 - smoothstep(60.0, 220.0, dist);
    let near2 = 1.0 - smoothstep(12.0, 60.0, dist);
    let web = worley(q * 1.1) * 0.40
        + mix(0.45, worley(q * 3.7 + vec2<f32>(3.1, 7.7)), near1) * 0.35
        + mix(0.45, worley(q * 12.0 + vec2<f32>(9.2, 1.3)), near2) * 0.25;
    // Dichte frisst das Gewebe von den Raendern her auf: duenn = nur Faeden, dicht = Decke
    let d_eff = density * (0.75 + 0.35 * streak);
    let coverage = smoothstep(0.0, 0.55, web + d_eff * 1.15 - 0.78) * smoothstep(0.02, 0.45, density);
    // Kielwasser: zusammenhaengender Schaumteppich, zu den Raendern spitzenartig
    let wf_c = clamp(wake_foam, 0.0, 1.0);
    let wake_cov = smoothstep(0.15, 0.7, wf_c * (1.45 - lace * 0.9) - (1.0 - streak) * 0.12);
    // Potenz: auf dunklem Wasser wirkt schon wenig Weiss hart, der Auslauf braucht mehr Weg
    let foam = pow(clamp(max(coverage, wake_cov), 0.0, 1.0), 1.8) * 0.9;
    density = max(density, wf_c);
    // Blasen unter der Oberflaeche: tuerkis aufgehellt, wo Schaum ist oder war
    let bubbles = clamp(max(density * 1.4, wake_bub * 0.9), 0.0, 1.0);

    // Wasserfarbe: tief dunkel, flach heller/gruenlicher
    var col = mix(ocean.shallow.rgb, ocean.deep.rgb, smoothstep(0.5, 14.0, g.x));
    col += vec3<f32>(0.02, 0.07, 0.065) * bubbles;

    // Lichtstreuung: Sonne scheint durch duenne Wellenkaemme (tuerkis), vor allem im Gegenlicht.
    // Als Albedo-Anteil, damit es mit der Beleuchtung (Tag/Nacht) mitgeht.
    if view_bindings::lights.n_directional_lights > 0u {
        let L = view_bindings::lights.directional_lights[0].direction_to_light;
        let V = normalize(cam - wpos);
        let back = pow(clamp(dot(V, -L), 0.0, 1.0), 4.0);
        let crest_h = clamp(height / max(hs_total(), 0.05) + 0.2, 0.0, 1.2);
        col += ocean.sss.rgb * (back * 0.8 + 0.2) * crest_h * (1.0 - foam);
    }

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // Schaum ist nicht einheitlich weiss: dichte Blasenhaufen hell, duenne Schleier grauer/gruenlicher
    let foam_col = mix(vec3<f32>(0.55, 0.66, 0.66), vec3<f32>(0.86, 0.89, 0.9), clamp(1.15 - lace, 0.0, 1.0));
    // Flachwasser ist klar: Grund sichtbar (Bildschirm-Durchsicht mit Brechung und Absorption).
    // Bevy: Durchsicht wird mit base_color * specular_transmission gefaerbt, Streulicht mit
    // base_color * (1 - specular_transmission) -> beides aus Koerperfarbe und Durchsichtfarbe aufteilen
    let clear_w = (1.0 - smoothstep(0.2, 5.0, g.x)) * (1.0 - foam) * 0.9;
    let body = mix(col, foam_col, foam);
    let see = clear_w * vec3<f32>(0.40, 0.54, 0.44);
    let base_rgb = body + see;
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    pbr_input.material.base_color = vec4<f32>(base_rgb, 1.0);
    pbr_input.material.specular_transmission = dot(see, luma) / max(dot(base_rgb, luma), 1e-4);
    pbr_input.material.thickness = clamp(g.x, 0.1, 6.0);
    // In der Ferne rauer (Wellen unter Pixelgroesse streuen das Licht breiter)
    let far_rough = mix(0.04, 0.16, smoothstep(40.0, 2500.0, dist));
    // Glitzern: einzelne Blasen spiegeln die Sonne (kleine glatte Punkte im rauen Schaum)
    let sparkle = step(0.93, hash(floor(p * 9.0) + floor(t * 6.0)));
    pbr_input.material.perceptual_roughness = mix(far_rough, mix(0.7, 0.12, sparkle), foam);
    // Schaum hat Koerper: Blasenhaufen wolben die Oberflaeche (Normale aus dem Zellmuster)
    let e = 0.08;
    let l0 = worley(q * 4.7);
    let lgx = (worley(q * 4.7 + vec2<f32>(e, 0.0)) - l0) / e;
    let lgz = (worley(q * 4.7 + vec2<f32>(0.0, e)) - l0) / e;
    let bump = vec3<f32>(wd.x * lgx - wd.y * lgz, 0.0, wd.y * lgx + wd.x * lgz) * 0.35;
    let nn = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), foam * 0.5) + bump * foam);
    pbr_input.N = nn;
    pbr_input.world_normal = nn;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);

    // Lichtnetz (Kaustik) am Grund im Flachwasser: Wellen buendeln das Sonnenlicht
    if view_bindings::lights.n_directional_lights > 0u && clear_w > 0.01 {
        let L = view_bindings::lights.directional_lights[0].direction_to_light;
        let cp = p * 1.1 + nn.xz * 1.5;
        // helle Linien dort, wo zwei Zellen aneinanderstossen (Netz statt Punkte)
        let c1 = worley_edge(cp + vec2<f32>(t * 0.21, t * 0.13));
        let c2 = worley_edge(cp * 1.37 - vec2<f32>(t * 0.17, -t * 0.11));
        let line = exp(-c1 * 7.0) * 0.6 + exp(-(c1 + c2) * 5.0) * 0.9;
        let caustic = line * (1.0 - smoothstep(25.0, 90.0, dist));
        out.color = vec4<f32>(out.color.rgb * (1.0 + caustic * clear_w * clamp(L.y * 3.0, 0.0, 1.0) * 0.7), out.color.a);
    }

    // Spiegelung der Szene (Schiffe, Kueste, Kraene) aus der Spiegelkamera, mit den Wellen verzerrt
    if ocean.refl_info.x > 0.5 {
        let distort = vec3<f32>(nn.x, 0.0, nn.z) * clamp(dist * 0.04, 0.6, 6.0);
        let clip = ocean.refl_vp * vec4<f32>(wpos + distort, 1.0);
        if clip.w > 0.0 {
            let ndc = clip.xy / clip.w;
            let ruv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
            if all(ruv > vec2<f32>(0.001)) && all(ruv < vec2<f32>(0.999)) {
                let r = textureSampleLevel(refl_tex, refl_samp, ruv, 0.0);
                // Die Spiegelung gilt fuer eine ebene Flaeche: bei hohen Wellen (und hoch ueber/unter der
                // Ruhelage) stimmt sie nicht mehr und blendet in den Himmel aus
                let calm = (1.0 - smoothstep(0.8, 3.0, hs)) * (1.0 - smoothstep(0.5, 1.8, abs(height)));
                let a = clamp(r.a, 0.0, 1.0) * calm;
                if a > 0.001 {
                    // Anteil ohne Spiegelglanz (nur Wasserkoerper, Schaum, Streuung)
                    var no_spec = pbr_input;
                    no_spec.material.reflectance = vec3<f32>(0.0);
                    let body = apply_pbr_lighting(no_spec);
                    let ndv = max(dot(nn, pbr_input.V), 0.0);
                    let fres = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
                    let mirrored = body.rgb + r.rgb * fres * (1.0 - foam);
                    out.color = vec4<f32>(mix(out.color.rgb, mirrored, a), out.color.a);
                }
            }
        }
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
