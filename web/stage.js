// All dimensions are CSS pixels. Only the backing store uses device pixels.
const stage = (() => {
  const poses = {};
  for (const name of ["portrait", "pose_idle_0", "pose_dance_60", "pose_groom_90",
    "pose_sleep_170", "pose_walk_left_40", "pose_walk_right_40"]) {
    const img = new Image();
    img.src = "kylie/" + name + ".png";
    poses[name] = img;
  }
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  const tau = 2 * Math.PI;
  const ink = "#322636", cream = "#fff4df";
  function oval(c, color, x, y, w, h, angle = 0) {
    c.fillStyle = color;
    c.beginPath(); c.ellipse(x,y,w,h,angle,0,tau); c.fill();
  }
  function path(c, color, d) {
    c.fillStyle = color;
    c.fill(new Path2D(d));
  }

  // Local coordinates run from the paws (0) up to the ears (−160).
  function animal(c, sp, tilt = 0, gaze = 0) {
    const fur = sp.fur, light = sp.accent, type = sp.id.split("_")[1];
    const dot = (...args) => oval(c,...args);
    const shape = (...args) => path(c,...args);
    const pair = fn => {
      for (const side of [-1,1]) {
        c.save(); c.scale(side,1); fn(side); c.restore();
      }
    };
    const eye = (x,y) => {
      dot(ink,x+gaze,y,5.5,7.5); dot("#fff",x+gaze-1,y-3,2,2);
    };
    const smile = y => {
      c.strokeStyle = ink; c.lineWidth = 2.4; c.lineCap = "round";
      c.stroke(new Path2D("M-8 "+y+" q4 7 8 0 q4 7 8 0"));
    };
    const head = y => { c.translate(0,y); c.rotate(tilt); c.translate(0,-y); };
    if (type === "penguin") {
      pair(() => {
        dot("#ffa443",20,-6,19,7,-.15);
        dot("#29435d",46,-53,12,34,-.53-tilt);
      });
      shape(fur,"M-48 -54 Q-43 -152 0 -147 Q43 -152 48 -54 C55 13 -55 13 -48 -54");
      dot("#fff4d9",0,-50,37,42);
      head(-101);
      dot(fur,0,-103,43,43);
      pair(()=>dot(light,15,-97,22,28,.26));
      eye(-19,-100); eye(19,-100);
      shape("#ffa032","M-12 -88 Q0 -99 12 -88 L0 -78Z");
      pair(()=>dot("#ffa899",26,-87,6,3));
      return;
    }
    if (type === "frog") {
      pair(()=>{
        dot("#419777",46,-24,24,28,.8);
        for(let i=0;i<3;i++) dot(fur,28+i*10,-6,9,6);
      });
      dot(fur,0,-42,46,38); dot(light,0,-35,32,28);
      head(-74);
      pair(()=>{
        dot(fur,34,-102,23,26);
        dot(cream,34,-103,17,18);
      });
      dot(fur,0,-73,65,35);
      eye(-33,-103); eye(33,-103);
      pair(()=>dot("#ffaf88",43,-72,9,5));
      shape(ink,"M-25 -69 Q0 -59 25 -69 Q1 -38 -25 -69");
      dot("#ff9095",0,-58,9,3);
      return;
    }
    const panda = type==="panda", bunny = type==="bunny", fox = type==="fox", dog = type==="shiba";
    if (fox) {
      shape("#cd4f31","M14 -10 C81 0 101 -39 73 -87 Q68 -59 36 -53Z");
      shape(cream,"M73 -87 Q70 -62 49 -57 L66 -51 65 -43 80 -46 Q83 -69 73 -87");
    } else if (dog) {
      c.strokeStyle = fur; c.lineWidth = 19; c.lineCap = "round";
      c.beginPath(); c.arc(42,-42,21,0,5.6); c.stroke();
      dot(cream,57,-56,9,10);
    } else if (bunny) dot("#fff",40,-23,18,17);
    else if (!panda) {
      c.strokeStyle=fur; c.lineWidth=12; c.lineCap="round";
      c.stroke(new Path2D("M26 -16 Q72 -8 68 -53 Q65 -72 80 -68"));
    }
    dot(panda ? light : fur,0,-45,panda?51:37,42);
    dot(panda?fur:light,0,-36,panda?36:24,29);
    pair(()=>{
      dot(panda?light:fur,23,-11,18,11);
      dot(panda?"#666579":light,23,-8,12,6);
      if (panda) dot(light,39,-50,13,22,.55);
    });
    head(-80);
    pair(()=>{
      if (bunny) {
        dot(fur,23,-126,14,41,.22);
        dot(sp.ear,23,-130,7,30,.22);
      } else if (panda) dot(light,40,-114,18,20,.4);
      else {
        shape(fox?ink:fur,fox?"M11 -104 L43 -156 45 -82Z":dog?"M13 -105 Q42 -167 43 -93Z":"M9 -109 L40 -144 45 -83Z");
        shape(fox?fur:sp.ear,"M20 -105 L37 -127 40 -94Z");
      }
    });
    if (fox) {
      shape(fur,"M-60 -82 Q-32 -166 0 -124 Q32 -166 60 -82 L0 -44Z");
      pair(()=>shape(cream,"M0 -54 Q20 -95 60 -82 Q30 -52 0 -44Z"));
    } else dot(fur,0,-86,bunny?43:51,bunny?37:41);
    pair(()=>{
      if (panda) dot(light,21,-83,13,18,.55);
      if (dog) dot(cream,20,-101,7,4,.1);
      if (dog || bunny) dot(cream,12,-70,dog?24:12,13);
      if (!dog && !panda && !fox && !bunny) dot("#bed890",19,-85,10,11);
      dot("#fc9993",33,-75,6,3);
    });
    eye(-19,-85); eye(19,-85);
    dot(bunny||type==="luna"?"#ec8e97":ink,0,-72,6,4);
    smile(-67);
  }

  function icon(sp) {
    if (sp.id === "cat_mochi") return poses.portrait.src;
    const c=document.createElement("canvas");
    c.width=c.height=180;
    const g=c.getContext("2d"); g.translate(90,172); animal(g,sp);
    return c.toDataURL();
  }
  function resize(canvas) {
    const w=canvas.clientWidth, h=canvas.clientHeight, d=Math.min(2,window.devicePixelRatio || 1);
    if (canvas.width!==Math.round(w*d) || canvas.height!==Math.round(h*d)) {
      canvas.width=Math.round(w*d); canvas.height=Math.round(h*d);
    }
    const c=canvas.getContext("2d");
    c.setTransform(d,0,0,d,0,0);
    return {c,w,h,d};
  }
  const horizons = {winter:"#bea8cd", spring:"#faa7a0", summer:"#f5c274", autumn:"#f39668",
    newyear:"#9963a1", halloween:"#e48774", starry:"#667bb0"};
  function landscape(c,w,h,theme,scene) {
    const winter=theme==="winter" || theme==="newyear";
    const grad=c.createLinearGradient(0,0,0,h*.76);
    grad.addColorStop(0,theme==="summer"?"#357d9e":"#19254a");
    grad.addColorStop(.58,theme==="winter"?"#586eac":"#635086");
    grad.addColorStop(1,horizons[theme]||"#c3c4d7");
    c.fillStyle=grad;c.fillRect(0,0,w,h);
    const mx=w*.76, my=h*.22, r=Math.min(w*.05,h*.069);
    const glow=c.createRadialGradient(mx,my,0,mx,my,4*r);
    glow.addColorStop(0,"#fff8cb77");glow.addColorStop(1,"#fff8cb00");
    c.fillStyle=glow;c.fillRect(0,0,w,h);
    oval(c,"#ffefc9",mx,my,r,r);
    for(let i=0;i<w/6;i++){
      const x=(i*173.6)%w, y=(i*i*17.78)%(h*.62);
      oval(c,"#fffbddaa",x,y,.6+i%3*.22,.6+i%3*.22);
      if(i%11===5){c.fillStyle="#fffbd6";c.fillRect(x-3,y-.5,6,1);c.fillRect(x-.5,y-3,1,6);}
    }
    for (let i=0;i<3;i++) {
      c.beginPath(); c.moveTo(0,h);
      for(let x=0;x<=w+3;x+=3) c.lineTo(x,h*(.53+i*.085)+h*(.05*Math.sin(x/69+i*2)+.04*Math.sin(x/31+i)));
      c.lineTo(w,h); c.fillStyle=["#62588499","#464d7b","#303e67"][i]; c.fill();
    }
    function pine(x,y,size) {
      c.save();c.translate(x,y);c.scale(size/100,size/100);
      for(let i=0;i<4;i++){
        const a=32-i*5,b=-(i*18);
        c.fillStyle="#1c3550";
        c.beginPath(); c.moveTo(-a,b);c.lineTo(0,b-48);c.lineTo(a,b);c.quadraticCurveTo(0,b+8,-a,b);c.fill();
        if(winter) path(c,"#a4c4e3","M"+(-a)+" "+b+" l"+a+" -48 -6 33 8 -2 -5 7Z");
      }
      c.restore();
    }
    for(let i=0;i<w/16;i++) pine(i*17,h*.74,h*(.09+.017*(i*7%5)));
    const buildings = scene==="village"? 9 : 4;
    for(let i=0;i<buildings;i++){
      const x=w*(.12+i*(.76/(buildings-1)));
      c.save();c.translate(x,h*.74);
      const scale=h/380*(scene==="village"?1.25:.74)*(1+i%2*.16);c.scale(scale,scale);
      c.fillStyle="#613f50";c.fillRect(-21,-32,42,32);c.fillRect(9,-54,6,31);
      path(c,winter?"#c2daee":"#c26e52","M-30 -30 L0 -58 30 -30Z");
      path(c,"#473454","M-21 -31 L0 -49 21 -31Z");
      c.fillStyle="#ffd694";
      for(let j=-13;j<=13;j+=10)c.fillRect(j,-21,6,9);
      oval(c,"#ffcd8660",0,-16,23,11);
      c.restore();
    }
    pine(w*.035,h*.8,h*.51); pine(w*.966,h*.78,h*.4);
    if(scene==="home"){
      c.fillStyle="#573742";
      c.fillRect(0,0,w*.11,h); c.fillRect(.89*w,0,w*.11,h);
      c.fillRect(0,0,w,h*.06); c.fillRect(.25*w,0,8,h);c.fillRect(.75*w,0,8,h);
      c.fillRect(0,.35*h,w,7);
    }
    const ground=c.createLinearGradient(0,h*.73,0,h);
    const home=scene==="home";
    ground.addColorStop(0,home?"#e2a479":winter?"#c8dcec":"#749a95");
    ground.addColorStop(1,home?"#925457":winter?"#7092c4":"#284c61");
    c.fillStyle=ground; c.fillRect(0,h*.74,w,h*.26);
    for(let i=0;i<w/8;i++){
      const x=i*113.2%w,y=h*(.75+(i*i*.0163)% .24);
      oval(c,"#edf7ff50",x,y,1+i%6,1);
    }
    if(home) oval(c,"#963e52",w/2,h*.871,Math.min(w*.41,h*.74),h*.09);
    // Warm garlands against the blue sky.
    c.lineWidth=1;c.strokeStyle="#151f3999";
    const wire=x=>h*(.032+.053*Math.sin(x/w*Math.PI*2)**2);
    c.beginPath();
    for(let x=0;x<w;x++) c.lineTo(x,wire(x));
    c.stroke();
    for(let x=12;x<w;x+=30) {
      const y=wire(x);
      oval(c,"#ffd07729",x,y+3,8,8);
      oval(c,x%4?"#ffe68f":"#ffc4a0",x,y+3,2.1,3);
    }
  }
  const back = document.createElement("canvas");
  let previous="", action="", start=0, direction=1, box;
  function react(kind,side=1) { action=kind; start=performance.now(); direction=side; }
  function draw(canvas,sp,now,theme,scene,state,particles,dt,wind) {
    const {w,h,c,d}=resize(canvas);
    if (!w || !h) return;
    const key=[w,h,d,theme,scene].join();
    if(previous!==key) {
      back.width=canvas.width;back.height=canvas.height;
      const g=back.getContext("2d");g.scale(d,d);landscape(g,w,h,theme,scene);
      previous=key;
    }
    c.drawImage(back,0,0,w,h);
    const count=state.particles && scene!=="home" ? Math.round(state.density*w/680) : 0;
    while(particles.length<count) {
      const z=particles.length%3;
      particles.push({x:Math.random(),y:Math.random(),z,drift:(Math.random()-.5)*18});
    }
    particles.length=count;
    for(const p of particles) {
      if(!motion.matches){
        p.x=(1+p.x+(p.drift+state.wind+wind)*dt/w)%1;
        p.y=(1+p.y+(theme==="summer"?-1:1)*dt*(17+p.z*19)/h)%1;
      }
      c.globalAlpha=.35+p.z*.26;
      oval(c,({spring:"#ffb8d2",summer:"#fff383",autumn:"#ffa24a",newyear:"#ffbad6"})[theme]||"#f4faff",
        p.x*w,p.y*h,1+p.z*.9,1+p.z*.9);
    }
    c.globalAlpha=1;
    if(!sp)return;
    const elapsed=(now-start)/1000;
    const walk=action==="walk"&&elapsed<1.6&&!motion.matches;
    const active=action&&elapsed<1.4;
    const lean=active&&!motion.matches ? Math.sin(Math.PI*Math.min(1,Math.max(0,elapsed-.08)/.95))*direction:0;
    const size=Math.min(h*.625,w*.61,252);
    const x=w/2-(walk?direction*Math.min(w*.18,116)*(1-elapsed/1.6):0),y=h*.86;
    box={x,y,size};
    oval(c,"#17245532",x,y,size*.33,size*.042);
    oval(c,"#17224a42",x,y,size*.24,size*.023);
    c.save(); c.translate(x,y);
    if (walk && ["animal_bunny","animal_frog"].includes(sp.id)) {
      c.translate(0,-size*.12*Math.sin(elapsed*Math.PI*2.5)**2);
    } else if (walk) c.rotate(Math.sin(elapsed*13)*(sp.id==="animal_penguin" ? .13 : .04));
    else if (elapsed>.17) c.rotate(lean*.054);
    c.shadowColor="#e0f9ffcc"; c.shadowBlur=4*d;
    if(sp.id==="cat_mochi") {
      const name=walk?(direction>0?"pose_walk_right_40":"pose_walk_left_40")
        :active&&action==="pet"?"pose_groom_90"
        :active&&action==="play"?"pose_dance_60"
        :action==="nap"?"pose_sleep_170"
        :active&&action==="feed"?"pose_idle_0":"portrait";
      const image=poses[name];
      if(image.naturalWidth) {
        const height=size*(name==="portrait"?1:1.16);
        const width=height*image.naturalWidth/image.naturalHeight;
        c.drawImage(image,-width/2,-height*(name==="portrait" ? .932 : .823),width,height);
      }
    } else {
      c.scale(size/167,size/167);
      animal(c,sp,lean*.12,active&&elapsed<.5?direction*2:0);
    }
    c.restore();
  }
  function hit(x,y) {
    return box && Math.abs(x-box.x)<box.size*.46 && y>box.y-box.size*.92 && y<box.y+6;
  }
  return {draw,react,icon,hit};
})();
