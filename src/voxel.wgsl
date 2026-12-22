// Project only the three camera-facing sides of each merged box.
struct Camera {
  right: vec4f,
  down: vec4f,
  eye: vec4f,
  shadows: array<vec4f, 8>,
}
@group(0) @binding(0) var<uniform> camera: Camera;
struct Vertex {
  @builtin(position) clip: vec4f,
  @location(0) color: vec4f,
  @location(1) normal: vec3f,
  @location(2) offset: vec3f,
  @location(3) extent: vec3f,
  @location(4) world: vec3f,
}
@vertex fn vs(@builtin(vertex_index) i:u32, @location(0) low:vec3f,
              @location(1) size:vec3f, @location(2) color:vec4f) -> Vertex {
  let j=i%6u;
  let u=select(0.,1.,j==1u || j==2u || j==4u);
  let v=select(0.,1.,j==2u || j==4u || j==5u);
  let hud=color.a>0.4 && color.a<0.6;
  let side=select(step(vec3f(0.),camera.eye.xyz),vec3f(1.),hud);
  var unit=vec3f(side.x,u,v);
  var normal=vec3f(1.,0.,0.);
  if i>=12u {unit=vec3f(u,v,side.z);normal=vec3f(0.,0.,1.);}
  else if i>=6u {unit=vec3f(v,side.y,u);normal=vec3f(0.,1.,0.);}
  let p=low+unit*size;
  var out:Vertex;
  out.clip=vec4f(dot(p,camera.right.xyz)*camera.right.w,
                 -dot(p,camera.down.xyz)*camera.down.w,
                 0.5-dot(p,camera.eye.xyz)/384.,1.);
  if hud {
    // Oblique projection of the raised letter faces in 640 x 416 HUD units.
    let screen=(p.xy+(size.z-p.z)*vec2f(0.36,0.64))*0.5;
    out.clip=vec4f(screen*vec2f(2./640.,-2./416.)+vec2f(-1.,1.),0.015-p.z*0.004,1.);
  }
  out.normal=normal*(side*2.-1.);
  out.color=color;
  out.offset=unit*size;
  out.extent=size;
  out.world=p;
  return out;
}
@fragment fn fs(in: Vertex) -> @location(0) vec4f {
  let n=in.normal;
  if in.color.a>0.4 && in.color.a<0.6 {
    return vec4f(in.color.rgb*dot(n,vec3f(0.6,0.36,1.)),1.);
  }
  let light=clamp(dot(n,normalize(vec3f(-0.38,0.86,0.50))),0.,1.);
  let sky=vec3f(0.61,0.66,0.78)+vec3f(0.44,0.38,0.27)*light;
  let edges=min(in.offset,in.extent-in.offset)+abs(n)*1000.;
  let rim=1.-smoothstep(0.,0.24,min(min(edges.x,edges.y),edges.z));
  var c=in.color.rgb*sky+vec3f(0.075,0.065,0.04)*rim;
  if n.y>0.5 {
    for(var i=0;i<8;i++){
      let shadow=camera.shadows[i];
      let h=shadow.y-in.world.y;
      let r=max(0.1,shadow.w+max(h,0.)*0.2);
      let delta=(in.world.xz-shadow.xz)/r;
      if shadow.w>0. && h>=-0.08 && h<24. {
        c*=1.-0.36*(1.-smoothstep(0.1,1.,dot(delta,delta)))*(1.-max(h,0.)/24.);
      }
    }
  }
  let mist=smoothstep(28.,116.,-dot(in.world,camera.eye.xyz));
  c=mix(c,vec3f(0.32,0.41,0.56),mist*0.55);
  c+=in.color.a*vec3f(0.10,0.23,0.20);
  return vec4f(c,1.);
}
