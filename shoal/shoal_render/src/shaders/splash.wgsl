// What a window shows before its renderer is made (ADR 0091): a picture, drawn over the
// window's colour through a viewport of the picture's own place.

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

#import fullscreen

@fragment
fn fs(i: FullOut) -> @location(0) vec4<f32> {
    return textureSample(picture, samp, i.uv);
}
