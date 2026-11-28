struct VertexOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@group(0) @binding(0) var pixel_frame: texture_2d<f32>;

@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> VertexOut {
    let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return VertexOut(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

@fragment
fn fragment_main(in: VertexOut) -> @location(0) vec4f {
    let size = textureDimensions(pixel_frame);
    let pixel = min(vec2u(in.uv * vec2f(size)), size - vec2u(1u));
    return textureLoad(pixel_frame, pixel, 0);
}
