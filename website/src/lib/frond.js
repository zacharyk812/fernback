// Draws one frond as SVG. curl 0 = open, 1 = tightly coiled.
export function frond({x=0,y=0,len=500,lean=0,bend=.5,curl=0,n=26,wide=.36,dark,light,stem}){
  const f=v=>v.toFixed(1);let a=-Math.PI/2+lean,px=x,py=y,back='',front='',line='',seg=len/n;
  for(let i=1;i<=n;i++){
    const t=i/n,step=seg*(1.25-.6*t)*(1-curl*.4*t);
    a+=bend/n+curl*Math.pow(t,2)*12/n;const ox=px,oy=py;px+=Math.cos(a)*step;py+=Math.sin(a)*step;
    line+=`<path d="M${f(ox)} ${f(oy)}L${f(px)} ${f(py)}" stroke-width="${f(len/70*(1-t*.85))}"/>`;
    if(i<4)continue;
    const L=len*wide*Math.pow(1.02-t,.7)*Math.min(1,.45+t*2.2)*(1-curl*.82*Math.pow(t,.4)),W=step*.62;
    for(const s of[-1,1]){
      const b=a+s*(1.2-.45*t),dx=Math.cos(b),dy=Math.sin(b),k=Math.max(3,Math.round(L/(W*.85)));
      const at=(u,v)=>{const g=L*.13*u*u;return f(px+dx*L*u-dy*v)+' '+f(py+dy*L*u+dx*v+g)};
      let up='',down='';
      for(let j=0;j<k;j++){const u=j/k,e=(j+1)/k,h=W*Math.pow(1-u,.55)*(j?1:.75);
        up+=`Q${at(u+.25/k,h*1.15)} ${at(u+1.05/k,h)}L${at(e,h*.38)}`;
        down=`L${at(u+1.05/k,-h)}Q${at(u+.25/k,-h*1.15)} ${at(u,-h*(j?.38:.1))}`+down}
      const p=`<path d="M${at(0,0)}${up}L${at(1.03,0)}${down}Z" fill="${s<0?dark:light}"/><path d="M${at(0,0)}Q${at(.5,0)} ${at(.96,0)}" stroke="${stem}" stroke-opacity=".55" stroke-width="${f(len/500)}" fill="none"/>`;
      s<0?back+=p:front+=p;
    }
  }
  return `<g>${back}${front}<g stroke="${stem}" stroke-linecap="round">${line}</g></g>`;
}
