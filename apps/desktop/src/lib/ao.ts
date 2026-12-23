/**
 * Screen-space ambient occlusion for the WebGL renderer (three.js no longer
 * ships one for WebGL). Scalable-AO style estimator:
 *
 * 1. Render view-space normals and depth (opaque meshes only).
 * 2. For each pixel, sample neighbours on a spiral inside a world-space
 *    radius and accumulate how much they rise above the surface.
 * 3. Blur at half resolution with a depth-aware (bilateral) filter.
 * 4. Multiply the scene colour by the occlusion.
 *
 * Works with perspective and orthographic cameras. Lines, sprites and transparent surfaces
 * (glass, the grid) neither receive nor cast occlusion.
 */
import * as THREE from 'three';
import { FullScreenQuad, Pass } from 'three/examples/jsm/postprocessing/Pass.js';

const VERT = /* glsl */ `
varying vec2 vUv;
void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }
`;

const VIEW_POS = /* glsl */ `
uniform mat4 invProjection;
vec3 viewPos(vec2 uv, float depth) {
  vec4 v = invProjection * vec4(uv * 2.0 - 1.0, depth * 2.0 - 1.0, 1.0);
  return v.xyz / v.w;
}
`;

const AO_FRAG = /* glsl */ `
uniform sampler2D tDepth;
uniform sampler2D tNormal;
uniform mat4 projection;
uniform vec2 resolution;
uniform float radius;
uniform float intensity;
uniform float bias;
varying vec2 vUv;
${VIEW_POS}
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
void main() {
  float d = texture2D(tDepth, vUv).x;
  if (d >= 0.99999) { gl_FragColor = vec4(1.0); return; }
  vec3 p = viewPos(vUv, d);
  vec3 n = normalize(texture2D(tNormal, vUv).xyz * 2.0 - 1.0);
  // Radius in UV units (vertical), shrinking with distance.
  // (Orthographic cameras have no foreshortening.)
  float near = projection[2][3] < -0.5 ? max(-p.z, 0.05) : 1.0;
  float r = radius * projection[1][1] * 0.5 / near;
  r = min(r, 0.25);
  vec2 aspect = vec2(resolution.y / resolution.x, 1.0);
  float a0 = hash(gl_FragCoord.xy) * 6.2831853;
  float occ = 0.0;
  float r2 = radius * radius;
  for (int i = 0; i < SAMPLES; i++) {
    float t = (float(i) + 0.5) / float(SAMPLES);
    float a = a0 + t * 6.2831853 * 7.0;
    vec2 s = vUv + vec2(cos(a), sin(a)) * (r * t) * aspect;
    if (s.x < 0.0 || s.x > 1.0 || s.y < 0.0 || s.y > 1.0) continue;
    vec3 q = viewPos(s, texture2D(tDepth, s).x);
    vec3 v = q - p;
    float vv = dot(v, v);
    float fall = max(r2 - vv, 0.0) / r2;
    occ += fall * max(dot(v, n) * inversesqrt(vv + 1e-4) - bias, 0.0);
  }
  float ao = clamp(1.0 - intensity * 2.0 * occ / float(SAMPLES), 0.0, 1.0);
  gl_FragColor = vec4(ao, ao, ao, 1.0);
}
`;

const BLUR_FRAG = /* glsl */ `
uniform sampler2D tAO;
uniform sampler2D tDepth;
uniform vec2 step;
varying vec2 vUv;
${VIEW_POS}
void main() {
  float z0 = -viewPos(vUv, texture2D(tDepth, vUv).x).z;
  float sum = 0.0;
  float wsum = 0.0;
  for (int k = -4; k <= 4; k++) {
    vec2 uv = vUv + step * float(k);
    float z = -viewPos(uv, texture2D(tDepth, uv).x).z;
    float w = exp(-float(k * k) / 8.0) * max(0.0, 1.0 - abs(z - z0) / (0.05 * abs(z0) + 0.02));
    sum += texture2D(tAO, uv).r * w;
    wsum += w;
  }
  float ao = wsum > 0.0 ? sum / wsum : 1.0;
  gl_FragColor = vec4(ao, ao, ao, 1.0);
}
`;

const COMPOSITE_FRAG = /* glsl */ `
uniform sampler2D tColor;
uniform sampler2D tAO;
uniform float strength;
varying vec2 vUv;
void main() {
  vec4 c = texture2D(tColor, vUv);
  float ao = texture2D(tAO, vUv).r;
  gl_FragColor = vec4(c.rgb * mix(1.0, ao, strength), c.a);
}
`;

function hideForAO(scene: THREE.Scene): THREE.Object3D[] {
  const hidden: THREE.Object3D[] = [];
  scene.traverseVisible((o) => {
    const any = o as THREE.Object3D & { isLine?: boolean; isPoints?: boolean; isSprite?: boolean; material?: THREE.Material | THREE.Material[] };
    const mats = any.material ? (Array.isArray(any.material) ? any.material : [any.material]) : [];
    const transparent = mats.some((m) => m.transparent || m.opacity < 1);
    if (any.isLine || any.isPoints || any.isSprite || transparent || o.userData.noAO) {
      o.visible = false;
      hidden.push(o);
    }
  });
  return hidden;
}

export class AOPass extends Pass {
  scene: THREE.Scene;
  camera: THREE.Camera;
  /** Occlusion radius in metres. */
  radius = 0.6;
  intensity = 1.35;
  /** 0 = off, 1 = full. */
  strength = 1;
  private normals: THREE.WebGLRenderTarget;
  private ao: THREE.WebGLRenderTarget;
  private blur: THREE.WebGLRenderTarget;
  private normalMaterial = new THREE.MeshNormalMaterial({ side: THREE.DoubleSide, blending: THREE.NoBlending });
  private aoMaterial: THREE.ShaderMaterial;
  private blurMaterial: THREE.ShaderMaterial;
  private compositeMaterial: THREE.ShaderMaterial;
  private quad = new FullScreenQuad();
  private clearColor = new THREE.Color();

  constructor(scene: THREE.Scene, camera: THREE.Camera, width: number, height: number, samples = 16) {
    super();
    this.scene = scene;
    this.camera = camera;
    const depth = new THREE.DepthTexture(width, height);
    this.normals = new THREE.WebGLRenderTarget(width, height, { depthTexture: depth, type: THREE.UnsignedByteType });
    const half = { type: THREE.UnsignedByteType, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter };
    this.ao = new THREE.WebGLRenderTarget(Math.max(1, width >> 1), Math.max(1, height >> 1), half);
    this.blur = this.ao.clone();
    const common = {
      invProjection: { value: new THREE.Matrix4() },
      tDepth: { value: depth },
    };
    this.aoMaterial = new THREE.ShaderMaterial({
      defines: { SAMPLES: Math.max(4, Math.round(samples)) },
      uniforms: {
        ...THREE.UniformsUtils.clone(common),
        tDepth: { value: depth },
        tNormal: { value: this.normals.texture },
        projection: { value: new THREE.Matrix4() },
        resolution: { value: new THREE.Vector2(width, height) },
        radius: { value: this.radius },
        intensity: { value: this.intensity },
        bias: { value: 0.07 },
      },
      vertexShader: VERT,
      fragmentShader: AO_FRAG,
      depthTest: false,
      depthWrite: false,
    });
    this.blurMaterial = new THREE.ShaderMaterial({
      uniforms: { ...THREE.UniformsUtils.clone(common), tDepth: { value: depth }, tAO: { value: null }, step: { value: new THREE.Vector2() } },
      vertexShader: VERT,
      fragmentShader: BLUR_FRAG,
      depthTest: false,
      depthWrite: false,
    });
    this.compositeMaterial = new THREE.ShaderMaterial({
      uniforms: { tColor: { value: null }, tAO: { value: this.ao.texture }, strength: { value: 1 } },
      vertexShader: VERT,
      fragmentShader: COMPOSITE_FRAG,
      depthTest: false,
      depthWrite: false,
    });
  }

  setSize(width: number, height: number) {
    this.normals.setSize(width, height);
    this.ao.setSize(Math.max(1, width >> 1), Math.max(1, height >> 1));
    this.blur.setSize(Math.max(1, width >> 1), Math.max(1, height >> 1));
    (this.aoMaterial.uniforms.resolution.value as THREE.Vector2).set(width, height);
  }

  render(renderer: THREE.WebGLRenderer, writeBuffer: THREE.WebGLRenderTarget, readBuffer: THREE.WebGLRenderTarget, _delta = 0, _mask = false) {
    void _delta;
    void _mask;
    const cam = this.camera as THREE.PerspectiveCamera;
    // 1. Normals and depth of opaque surfaces.
    const hidden = hideForAO(this.scene);
    const background = this.scene.background;
    const override = this.scene.overrideMaterial;
    const clearAlpha = renderer.getClearAlpha();
    renderer.getClearColor(this.clearColor);
    this.scene.background = null;
    this.scene.overrideMaterial = this.normalMaterial;
    renderer.setRenderTarget(this.normals);
    renderer.setClearColor(0x7f7fff, 1);
    renderer.clear();
    renderer.render(this.scene, cam);
    this.scene.overrideMaterial = override;
    this.scene.background = background;
    for (const o of hidden) o.visible = true;

    // 2. Occlusion at half resolution.
    const inv = cam.projectionMatrixInverse;
    const u = this.aoMaterial.uniforms;
    u.invProjection.value.copy(inv);
    u.projection.value.copy(cam.projectionMatrix);
    u.radius.value = this.radius;
    u.intensity.value = this.intensity;
    this.quad.material = this.aoMaterial;
    renderer.setRenderTarget(this.ao);
    this.quad.render(renderer);

    // 3. Bilateral blur, horizontal then vertical.
    const b = this.blurMaterial.uniforms;
    b.invProjection.value.copy(inv);
    this.quad.material = this.blurMaterial;
    b.tAO.value = this.ao.texture;
    (b.step.value as THREE.Vector2).set(1 / this.ao.width, 0);
    renderer.setRenderTarget(this.blur);
    this.quad.render(renderer);
    b.tAO.value = this.blur.texture;
    (b.step.value as THREE.Vector2).set(0, 1 / this.ao.height);
    renderer.setRenderTarget(this.ao);
    this.quad.render(renderer);

    // 4. Composite into the output.
    const c = this.compositeMaterial.uniforms;
    c.tColor.value = readBuffer.texture;
    c.strength.value = this.strength;
    this.quad.material = this.compositeMaterial;
    renderer.setRenderTarget(this.renderToScreen ? null : writeBuffer);
    this.quad.render(renderer);
    renderer.setClearColor(this.clearColor, clearAlpha);
  }

  dispose() {
    this.normals.depthTexture?.dispose();
    this.normals.dispose();
    this.ao.dispose();
    this.blur.dispose();
    this.normalMaterial.dispose();
    this.aoMaterial.dispose();
    this.blurMaterial.dispose();
    this.compositeMaterial.dispose();
    this.quad.dispose();
  }
}
