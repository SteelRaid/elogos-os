// Chess OS GLSL translation of FluidWin's HLSL liquid-glass shader
// (vetro_liquido.h CODICE_HLSL, MIT (c) 2026 Clooudy; kept verbatim in
// vetro_liquido_portable.h). For a future KWin effect / egui glow panel:
// KWin supplies the blurred backdrop texture (replacing DWM BackdropBrush),
// uniforms come from FluidWin's own calcolaFotogramma() CostantiGpu.
// NOT yet wired into KWin - the CPU proof binary renders the same math.
#version 330 core
uniform sampler2D backdrop;
uniform vec2 resolution;
uniform vec2 dockC, dockH, bollaC, bollaH, topA, topB, botA, botB;
uniform float rDock, rBolla, topRa, topRb, botRa, botRb, kTop, kBot, kFilo;
uniform float mode, thickness, bezelW, ior, dispersion, specular;
uniform float innerShadow, outerShadow, tintOpacity, edgeLight;
uniform vec3 tint;
uniform vec2 dirN;
uniform float axisT, spanTop, arrowTop, spanBot, arrowBot;
out vec4 fragColor;

float sdRoundedBox(vec2 p, vec2 b, float r) {
    float rr = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + rr;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - rr;
}
float sdTaperedDrop(vec2 p, vec2 a, vec2 b, float ra, float rb) {
    vec2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h) - mix(ra, rb, h);
}
float smin(float a, float b, float k) {
    if (k <= 0.001) return min(a, b);
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}
float sdBoxViscoso(vec2 p, vec2 c, vec2 h, float r, vec2 outDir,
                   float span, float arrow) {
    if (arrow <= 0.01 || span <= 1.0) return sdRoundedBox(p - c, h, r);
    float xi = abs(abs(outDir.x) > 0.5 ? p.y - axisT : p.x - axisT);
    float u = clamp(xi / span, 0.0, 1.0);
    float s = 1.0 - u * u;
    float delta = arrow * s * s;
    float d = sdRoundedBox(p - (c + outDir * delta * 0.5),
                           h + abs(outDir) * delta * 0.5, r);
    float slope = 4.0 * arrow * u * s / span;
    float w = clamp(0.5 + dot(p - c, outDir) / max(min(h.x, h.y), 4.0), 0.0, 1.0);
    return d / sqrt(1.0 + w * slope * slope);
}
float sceneSDF(vec2 p) {
    if (mode < 0.5) return sdRoundedBox(p - dockC, dockH, rDock);
    float dDock = sdBoxViscoso(p, dockC, dockH, rDock, dirN, spanBot, arrowBot);
    float dBolla = sdBoxViscoso(p, bollaC, bollaH, rBolla, -dirN, spanTop, arrowTop);
    float dTop = dBolla, dBot = dDock;
    if (kTop > 0.02) dTop = smin(dBolla, sdTaperedDrop(p, topA, topB, topRa, topRb), kTop);
    if (kBot > 0.02) dBot = smin(dDock, sdTaperedDrop(p, botA, botB, botRa, botRb), kBot);
    return smin(dTop, dBot, kFilo);
}
void profile(float t, out float h, out float dh) {  // convex squircle
    float s = clamp(1.0 - t, 0.002, 0.9995);
    float base = max(1.0 - s * s * s * s, 1e-6);
    h = pow(base, 0.25);
    dh = s * s * s * pow(base, -0.75);
}
float snell(float h, float dh, float bz, float n) {
    float ang = atan(dh * (thickness / max(bz, 1.0)));
    return h * thickness * (tan(ang) - tan(asin(clamp(sin(ang) / max(n, 1.01), -0.999, 0.999))));
}
void main() {
    vec2 p = gl_FragCoord.xy;
    p.y = resolution.y - p.y;
    float sd = sceneSDF(p);
    float mask = 1.0 - smoothstep(-0.75, 0.75, sd);
    vec2 uv = gl_FragCoord.xy / resolution;
    if (mask <= 0.001) {
        float sh = outerShadow * exp(-(sd * sd) / 196.0) * 0.52;
        fragColor = vec4(0.0, 0.0, 0.0, sh);
        return;
    }
    float dist = max(-sd, 0.0);
    float bz = max(4.0, bezelW);
    float t = clamp(dist / bz, 0.0, 1.0);
    float e = 0.65;
    vec2 grad = vec2(sceneSDF(p + vec2(e, 0)) - sceneSDF(p - vec2(e, 0)),
                     sceneSDF(p + vec2(0, e)) - sceneSDF(p - vec2(0, e)));
    grad = length(grad) > 1e-5 ? normalize(grad) : vec2(0, -1);
    float h, dh; profile(t, h, dh);
    vec3 refr = vec3(
        texture(backdrop, uv - vec2(grad.x, -grad.y) * snell(h, dh, bz, max(1.02, ior - dispersion)) / resolution).r,
        texture(backdrop, uv - vec2(grad.x, -grad.y) * snell(h, dh, bz, ior) / resolution).g,
        texture(backdrop, uv - vec2(grad.x, -grad.y) * snell(h, dh, bz, ior + dispersion) / resolution).b);
    float lum = dot(refr, vec3(0.2126, 0.7152, 0.0722));
    refr = clamp(mix(vec3(lum), refr, 1.22), 0.0, 1.0);
    refr *= 1.0 - clamp((1.0 - smoothstep(0.0, bz * 0.62, dist)) * innerShadow * 0.45, 0.0, 1.0);
    refr = refr * (1.0 - tintOpacity) + tint * tintOpacity;
    float dotTop = clamp(dot(grad, normalize(vec2(-0.38, -0.925))), 0.0, 1.0);
    float dotBack = clamp(dot(grad, normalize(vec2(0.45, 0.89))), 0.0, 1.0) * 0.45;
    float rim = 1.0 - smoothstep(0.0, bz * 0.46, dist);
    float spec = pow(clamp(dotTop + dotBack, 0.0, 1.0) * rim, 1.35) * specular;
    float filo = (1.0 - smoothstep(0.0, 1.8, dist)) * edgeLight * mix(0.36, 0.95, clamp(-grad.y, 0.0, 1.0));
    float aSpec = clamp(spec * 0.78 + filo * 0.85, 0.0, 1.0);
    refr = refr * (1.0 - aSpec) + vec3(0.97, 0.98, 1.0) * aSpec;
    fragColor = vec4(refr * mask, mask);
}
