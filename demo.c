#include <cairo.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#define W 1280
#define H 500
#define SW 570
#define SH 316
#define SY 96
#define FPS 25
#define N 210
#define PI 3.14159265359
#define RGB(q) ((q>>16)&255)/255.,((q>>8)&255)/255.,(q&255)/255.
static cairo_t *c;
static cairo_surface_t *base,*out;
static int ox[]={45,665};
static double sat(double a){return a<0?0:a>1?1:a;}
static double ease(double a){a=sat(a);return a*a*(3-2*a);}
static void col(int q,double a){cairo_set_source_rgba(c,RGB(q),a);}
static void fill(int q){col(q,1);cairo_fill(c);}
static void stroke(int q,double w){col(q,1);cairo_set_line_width(c,w);cairo_stroke(c);}
static void p(double x,double y){cairo_move_to(c,x,y);}
static void l(double x,double y){cairo_line_to(c,x,y);}
static void rect(double x,double y,double w,double h){cairo_rectangle(c,x,y,w,h);}
static void box(double x,double y,double w,double h,int color){rect(x,y,w,h);fill(color);}
static void circle(double x,double y,double r){cairo_new_sub_path(c);cairo_arc(c,x,y,r,0,2*PI);}
static void dot(double x,double y,double r,int color){circle(x,y,r);fill(color);}
static void rr(double x,double y,double w,double h,double r){cairo_new_sub_path(c);cairo_arc(c,x+w-r,y+r,r,-PI/2,0);cairo_arc(c,x+w-r,y+h-r,r,0,PI/2);cairo_arc(c,x+r,y+h-r,r,PI/2,PI);cairo_arc(c,x+r,y+r,r,PI,PI*1.5);cairo_close_path(c);}
static void grad(int a,int b,double y,double y2){cairo_pattern_t *q=cairo_pattern_create_linear(0,y,0,y2);cairo_pattern_add_color_stop_rgb(q,0,RGB(a));cairo_pattern_add_color_stop_rgb(q,1,RGB(b));cairo_set_source(c,q);cairo_fill(c);cairo_pattern_destroy(q);}
static void glow(double x,double y,double r,int a,double opacity){cairo_pattern_t *q=cairo_pattern_create_radial(x,y,0,x,y,r);cairo_pattern_add_color_stop_rgba(q,0,RGB(a),opacity);cairo_pattern_add_color_stop_rgba(q,1,RGB(a),0);cairo_set_source(c,q);cairo_paint(c);cairo_pattern_destroy(q);}
static void line(double x,double y,double x2,double y2,int rgb,double w){p(x,y);l(x2,y2);stroke(rgb,w);}
static void star(double x,double y,double s,int color){p(x,y-s);l(x+s*.23,y-s*.23);l(x+s*.82,y);l(x+s*.23,y+s*.23);l(x,y+s);l(x-s*.23,y+s*.23);l(x-s*.82,y);l(x-s*.23,y-s*.23);fill(color);}
static void poly(int color,int n,const double *pts){p(pts[0],pts[1]);for(int i=1;i<n;i++)l(pts[2*i],pts[2*i+1]);cairo_close_path(c);fill(color);}
#define POLY(q,...) poly(q,sizeof((double[]){__VA_ARGS__})/sizeof(double)/2,(double[]){__VA_ARGS__})
static void tree(double x,double y,double h,int color){box(x-h*.016,y-h*.6,h*.032,h*.61,color);for(int j=0;j<5;j++){double t=h*.125*j,w=h*(.065+j*.023);POLY(color,x,y-h+t,x-w,y-h+t+h*(.27+j*.03),x+w,y-h+t+h*(.27+j*.03));}}
static double rnd(){return (double)rand()/RAND_MAX;}
static void scene(){
  srand(113);
  rect(0,0,SW,SH);grad(0x484694,0xd688b1,0,151);
  for(int i=0;i<10;i++){col(0x100c36,.08);rect(0,i*14,570,14);cairo_fill(c);}
  rect(0,0,570,218);cairo_pattern_t *sky=cairo_pattern_create_linear(0,0,0,208);
  int colors[]={0x383777,0x7c5cad,0xcd80b2,0xff9d99,0xffcf91};for(int j=0;j<5;j++)cairo_pattern_add_color_stop_rgb(sky,j/4.,RGB(colors[j]));cairo_set_source(c,sky);cairo_fill(c);cairo_pattern_destroy(sky);
  for(int i=0;i<64;i++){double x=rnd()*570,y=rnd()*115;circle(x,y,.35+rnd()*.82);col(0xfff3e6,.3+rnd()*.6);cairo_fill(c);}
  star(72,58,4,0xffefd9);star(216,30,4.7,0xfceaff);star(426,54,3.5,0xfff1de);star(496,28,3,0xffffff);star(261,81,2.8,0xf7e0d8);
  glow(339,123,140,0xffac84,.62);dot(339,128,57,0xffe3ae);
  for(int j=0;j<7;j++){double x=(j*193+67)%555-55,y=81+j*11;col(0xffdda7,.26);rr(x,y,32+j*7,2,1);cairo_fill(c);}
  POLY(0xbb72a0,0,152,83,118,129,155,183,135,220,155,240,151,280,174,317,153,343,166,407,119,460,159,560,124,580,214,0,221);
  POLY(0x81599b,0,130,37,92,81,132,107,145,150,111,190,146,211,144,260,181,291,166,328,194,364,169,375,162,392,167,471,105,503,142,570,97,570,225,0,225);
  POLY(0xf4a6ab,99,151,150,111,184,141,155,130,146,136,150,123,137,135,139,130);
  POLY(0xd785af,401,160,471,105,499,138,476,125,471,119,457,133,455,128,434,146,440,137);
  POLY(0x514485,0,120,55,158,76,154,126,187,144,179,161,183,219,143,263,180,279,183,317,208,364,185,398,183,444,153,455,158,500,142,570,154,570,225,0,225);
  POLY(0xb47db4,164,182,219,143,253,172,230,162,216,158,213,168,208,161,190,174,192,168);
  POLY(0x38376e,0,149,29,159,79,192,115,198,170,182,190,192,214,192,259,212,329,215,386,200,445,196,470,174,525,156,570,148,570,230,0,230);
  rect(0,214,SW,102);grad(0xa096da,0x34376c,214,316);
  for(int i=0;i<65;i++) {double x=rnd()*570,y=216+95*rnd();col(0xe1c0fe,.25);rr(x,y,2+rnd()*42,.7+rnd(),.35);cairo_fill(c);}
  for(int i=0;i<19;i++){double y=215+i*3.5;col(0xffceb0,.85-i*.035);rr(337+(rnd()-.5)*32-i*1.2,y,5+rnd()*(21+i*2),1+rnd(),.5);cairo_fill(c);}
  POLY(0x282c5b,0,180,66,197,99,205,129,204,192,224,220,227,254,235,0,241);
  POLY(0x262950,570,168,532,183,488,204,443,217,415,227,370,231,570,238);
  for(int i=0;i<65;i++){double x=rnd()*172;tree(x,195+x*.19,(9+rnd()*28)*(1-x/230),0x282c5b);x=570-rnd()*123;tree(x,191+(570-x)*.28,9+rnd()*22,0x262950);}
  POLY(0x171d43,0,214,60,236,136,254,166,266,201,279,234,299,319,316,0,316);
  POLY(0x171d43,570,215,508,240,472,259,440,269,432,284,351,308,315,316,570,316);
  for(int side=0;side<2;side++)for(int i=0;i<36;i++){double x=rnd()*144;tree(side?570-x:x,236+x*.25,15+rnd()*(100-x*.56),0x171d43);}
  POLY(0x101632,0,261,97,284,171,289,270,316,0,316);POLY(0x101632,570,269,490,287,393,316,570,316);
  tree(52,292,143,0x101632);tree(99,302,83,0x101632);tree(521,306,129,0x101632);tree(486,309,78,0x101632);
  for(int i=0;i<3;i++){double x=247+17*i,y=100+(i==1?-10:i*2),w=i==1?7:5;p(x-w,y-3);l(x,y);l(x+w,y-3);stroke(0x4e3964,1.7);}
}
static void window(int x,int y,int w,int h,int index){
  cairo_save(c);cairo_translate(c,x,y);rr(0,0,w,h,10);cairo_clip(c);
  box(0,0,w,h,0x303951);for(int j=0;j<3;j++)dot(14+j*10,12,2.5,j==0?0xff998d:j==1?0xffd59d:0x8ce0c2);
  rr(w/2-20,11,40,2.5,1.25);fill(0x66718a);line(w-18,12,w-10,12,0x95a3bf,1.5);
  cairo_translate(c,0,24);h-=24;rect(0,0,w,h);cairo_clip(c);
  if(index==0){
    box(0,0,w,h,0xffb780);dot(113,113,81,0xffedbb);dot(113,113,58,0xfe795d);
    for(int i=0;i<9;i++){cairo_new_sub_path(c);cairo_arc(c,300,130,49+i*10,PI,2*PI);col(0x9c384a,.54);cairo_set_line_width(c,2.1);cairo_stroke(c);}
    POLY(0xe55654,0,174,76,117,148,170,230,114,322,177,322,272,0,272);
    POLY(0x983651,0,185,104,225,279,98,322,132,322,272,0,272);
    POLY(0x3e2b53,0,118,182,245,322,145,322,272,0,272);
    for(int j=0;j<14;j++)line(-12,140+j*10,184,277+j*10,0xdd7774,2);
    POLY(0x242645,66,272,322,190,322,272);
    star(42,40,9,0xfff3c3);star(188,51,6,0xfff3c3);
  } else if(index==1){
    box(0,0,w,h,0x104752);
    for(int i=0;i<18;i++)for(int j=0;j<9;j++)dot(8+12*i,10+12*j,.8,0x347079);
    for(int j=0;j<11;j++){for(int x=-1;x<=w+1;x++) {double y=58+21*sin(x*.034+j*.16)+7*cos(.061*x)-15+j*3.2; if(x==-1)p(x,y);else l(x,y);}stroke(j==0?0xffeab7:j<6?0x68e2c4:0x3cb3b4,1.8);}
    dot(125,36,6,0x104752);dot(125,36,4,0xffeab7);
  } else {
    box(0,0,w,h,0x38306d);
    for(int j=-6;j<12;j++){line(j*30,0,j*30+210,122,0x4f4585,1);line(j*30,0,j*30-210,122,0x4f4585,1);}
    for(int j=2;j>=0;j--){int y=40+18*j;int a[]={0xd7bbff,0xa488f4,0x7568d5};POLY(a[j],109,y-28,163,y,109,y+28,55,y);}
    POLY(0x7b58cf,109,25,137,40,109,55,81,40);star(172,24,7,0xffdba8);star(41,84,5,0xdbd2ff);
  }
  cairo_restore(c);rr(x+.5,y+.5,w-1,h+23,10);stroke(0x434b69,1);
}
static void monitor(int k){
  cairo_save(c);cairo_translate(c,ox[k],SY);
  cairo_save(c);cairo_translate(c,285,372);cairo_scale(c,1,.055);glow(0,0,210,0x000000,.65);cairo_restore(c);
  POLY(0x434b68,247,322,323,322,330,368,240,368);
  rect(248,329,74,34);grad(0x171d33,0x46506f,329,363);
  rr(190,364,190,9,4.5);grad(0x727c99,0x46506e,364,373);
  rr(-11,-11,592,341,19);fill(0x232b43);rr(-11,-11,592,341,19);stroke(0x525d7e,1.6);
  rr(-6,-6,582,328,13);fill(0x0a0e1c);rr(0,0,570,316,8);cairo_save(c);cairo_clip(c);
  if(k)scene();else{box(0,0,570,316,0x161d33);window(10,10,322,296,0);window(342,10,218,143,1);window(342,163,218,143,2);}cairo_restore(c);
  dot(285,325,1.5,0x8995b2);cairo_restore(c);
}
static void label(int k,int state){
  const char *s=k?"Drag a region":"Click a window";
  cairo_select_font_face(c,"Adwaita Sans",CAIRO_FONT_SLANT_NORMAL,CAIRO_FONT_WEIGHT_BOLD);cairo_set_font_size(c,28);cairo_text_extents_t e;cairo_text_extents(c,s,&e);
  double x=round(ox[k]+285-(e.width+44)/2);double y=46;
  cairo_save(c);cairo_translate(c,x,y);int ink=state==2?0x77e4c8:0x91bdff;
  if(state==2){circle(14,0,13);stroke(ink,2.5);p(8,-.5);l(12,4);l(20,-5);stroke(ink,2.7);}
  else if(!k){rr(1,-11,27,22,4);stroke(ink,2.5);line(2,-4,27,-4,ink,2);dot(6,-7.5,1,ink);dot(10,-7.5,1,ink);}
  else{for(int j=0;j<4;j++){int a=j%2?27:1,b=j<2?-11:11;p(a+(a==1?7:-7),b);l(a,b);l(a,b+(b>0?-6:6));stroke(ink,2.7);}dot(14,0,2.3,ink);}
  col(state==1?0xf1f5ff:0xc5cde4,1);p(43,10);cairo_show_text(c,s);cairo_restore(c);
}
static void bg(){
  box(0,0,W,H,0x0e1220);monitor(0);monitor(1);
}
static void mask(int k,int x,int y,int w,int h){
  cairo_save(c);cairo_translate(c,ox[k],SY);rr(0,0,SW,SH,8);cairo_clip(c);
  rect(0,0,SW,SH);rect(x,y,w,h);cairo_set_fill_rule(c,CAIRO_FILL_RULE_EVEN_ODD);col(0x0c1021,.66);cairo_fill(c);
  cairo_set_line_join(c,CAIRO_LINE_JOIN_MITER);
  if(w>4&&h>4){rect(x+1.5,y+1.5,w-3,h-3);stroke(0x8fc2ff,3);}
  cairo_restore(c);
}
static void cursor(double x,double y,double click,int down){
  cairo_save(c);cairo_translate(c,round(x),round(y));
  if(click>=0 && click<.38){double u=click/.38;circle(0,0,7+25*(1-(1-u)*(1-u)));col(0xffffff,1-u);cairo_set_line_width(c,3);cairo_stroke(c);}
  for(int j=0;j<2;j++){for(int k=0;k<4;k++){p(0,5);l(0,14);cairo_rotate(c,PI/2);}stroke(j?0xffffff:0x091325,j?2.4:5.6);}
  dot(0,0,3.2,0x0b1124);dot(0,0,down?2.3:1.7,down?0x8dc4ff:0xffffff);cairo_restore(c);
}
// Time in seconds; all points are relative to the left display's content origin.
static double path[][3]={{0,430,65},{.52,430,65},{1.12,464,233},{1.53,464,233},{2.34,171,146},{3.26,171,146},{4.17,770,49},{4.72,770,49},{6.34,1102,266},{7.08,1102,266},{7.77,733,154},{8.4,430,65}};
static void draw(double t){
  cairo_set_source_surface(c,base,0,0);cairo_paint(c);
  int j=0;while(path[j+1][0]<t)j++;double *a=path[j],*b=path[j+1],u=ease((t-a[0])/(b[0]-a[0]));
  double x=a[1]+u*(b[1]-a[1]),y=a[2]+u*(b[2]-a[2]);
  if(t>4.72&&t<6.34){double d=ease((t-4.72)/1.62);x=770+332*d;y=49+217*d;}
  int L=t<2.98||t>=8.11?1:t<3.93?2:0;
  int R=t>=4.05&&t<6.78?1:t>=6.78&&t<7.93?2:0;
  label(0,L);label(1,R);
  if(L==1){if(x<337)mask(0,10,10,322,296);else if(y<158)mask(0,342,10,218,143);else mask(0,342,163,218,143);}
  if(R==1){int w=t>=4.72?(int)round(x)-770:0,h=t>=4.72?(int)round(y)-49:0;mask(1,150,49,w,h);}
  double click=t>=6.51?t-6.51:t>=4.72?t-4.72:t>=2.62?t-2.62:-1;
  cursor(ox[0]+x,SY+y,click,t>=4.72&&t<6.51);
}
int main(int argc,char **argv){
  base=cairo_image_surface_create(CAIRO_FORMAT_RGB24,W,H);c=cairo_create(base);cairo_set_line_cap(c,CAIRO_LINE_CAP_ROUND);bg();cairo_destroy(c);
  out=cairo_image_surface_create(CAIRO_FORMAT_RGB24,W,H);c=cairo_create(out);cairo_set_line_cap(c,CAIRO_LINE_CAP_ROUND);
  if(argc>1){draw(atof(argv[1]));return cairo_surface_write_to_png(out,"preview.png");}
  for(int n=0;n<N;n++){draw((double)n/FPS);cairo_surface_flush(out);if(fwrite(cairo_image_surface_get_data(out),4,W*H,stdout)!=W*H)return 1;}return 0;
}
