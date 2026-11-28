struct VertexOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) environment: vec2f,
    @location(2) opacity: f32,
}

@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var pixels: sampler;

@vertex
fn vertex_main(
    @location(0) position: vec4f,
    @location(1) uv: vec2f,
    @location(2) environment: vec2f,
    @location(3) opacity: f32,
) -> VertexOut {
    return VertexOut(position, uv, environment, opacity);
}

// World fog mixes in linear color; this is the sRGB horizon color #A8C8CF.
const HORIZON = vec3f(0.391572, 0.57758, 0.62396);
const BAYER = array<u32, 16>(
    0u, 8u, 2u, 10u,
    12u, 4u, 14u, 6u,
    3u, 11u, 1u, 9u,
    15u, 7u, 13u, 5u,
);

@fragment
fn fragment_main(in: VertexOut) -> @location(0) vec4f {
    var color = textureSample(atlas, pixels, in.uv);
    color.a *= in.opacity;
    if color.a < 0.01 {
        discard;
    }
    // Screen-space stipple lets scenery fade while its surviving pixels keep depth.
    let pixel = vec2u(in.position.xy) & vec2u(3u);
    let threshold = (f32(BAYER[pixel.y * 4u + pixel.x]) + 0.5) / 16.0;
    if in.environment.y < threshold {
        discard;
    }
    return vec4f(mix(color.rgb, HORIZON, in.environment.x), color.a);
}
