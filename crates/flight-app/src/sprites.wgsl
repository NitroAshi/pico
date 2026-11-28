struct VertexOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) opacity: f32,
}

@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var pixels: sampler;

@vertex
fn vertex_main(@location(0) position: vec4f, @location(1) uv: vec2f, @location(2) opacity: f32) -> VertexOut {
    return VertexOut(position, uv, opacity);
}

@fragment
fn fragment_main(in: VertexOut) -> @location(0) vec4f {
    var color = textureSample(atlas, pixels, in.uv);
    color.a *= in.opacity;
    if color.a < 0.01 {
        discard;
    }
    return color;
}
