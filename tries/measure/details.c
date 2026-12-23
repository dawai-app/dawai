#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#define R 48000.0
typedef struct{double b0,b1,b2,a1,a2,x1,x2,y1,y2;}Q;
static double q(Q*f,double x){double y=f->b0*x+f->b1*f->x1+f->b2*f->x2-f->a1*f->y1-f->a2*f->y2;f->x2=f->x1;f->x1=x;f->y2=f->y1;f->y1=y;return y;}
static Q pass(int hi,double hz,double Qf){double w=2*M_PI*hz/R,c=cos(w),a=sin(w)/2/Qf,n=1+a;Q f={0};double k=hi?(1+c)/2:(1-c)/2;f.b0=k/n;f.b1=(hi?-2*k:2*k)/n;f.b2=k/n;f.a1=-2*c/n;f.a2=(1-a)/n;return f;}
static long N;static double*L[2];
static void load(char*p){FILE*f=fopen(p,"rb");unsigned char h[12];fread(h,1,12,f);int fmt=0,bits=0;for(;;){unsigned char c[8];if(fread(c,1,8,f)!=8)exit(1);unsigned n=c[4]|c[5]<<8|c[6]<<16|(unsigned)c[7]<<24;if(!memcmp(c,"fmt ",4)){unsigned char b[64];fread(b,1,n,f);fmt=b[0]|b[1]<<8;bits=b[14]|b[15]<<8;if(fmt==0xfffe)fmt=b[24];}else if(!memcmp(c,"data",4)){unsigned char*d=malloc(n);n=fread(d,1,n,f);int B=bits/8;N=n/(2*B);for(int s=0;s<2;s++){L[s]=malloc(N*8);for(long i=0;i<N;i++){unsigned char*x=d+(2*i+s)*B;double v;if(fmt==3){float t;memcpy(&t,x,4);v=t;}else if(B==3)v=((int)(x[0]<<8|x[1]<<16|(unsigned)x[2]<<24))/2147483648.0;else v=(short)(x[0]|x[1]<<8)/32768.0;L[s][i]=v;}}printf("%s: format %d, %d bits, %.2f s\n",p,fmt,bits,N/R);return;}else fseek(f,n,SEEK_CUR);}}
static double*band(int s,double lo,double hi){double*o=malloc(N*8);Q a=pass(1,lo?lo:20,.541),b=pass(1,lo?lo:20,1.307),c=pass(0,hi,.541),d=pass(0,hi,1.307);for(long i=0;i<N;i++){double x=L[s][i];if(lo)x=q(&b,q(&a,x));if(hi<23000)x=q(&d,q(&c,x));o[i]=x;}return o;}
static double pw(double*a,long i,long j){double e=0;if(j>N)j=N;for(long k=i;k<j;k++)e+=a[k]*a[k];return j>i?e/(j-i):0;}
static double db(double p){return 10*log10(p+1e-20);}
static double*K[2];
static double lufs(long i,long j){/* gated, BS.1770 */double bl[20000];int n=0;for(long k=i;k+19200<=j&&k+19200<=N;k+=4800)bl[n++]=pw(K[0],k,k+19200)+pw(K[1],k,k+19200);double s=0;int m=0;for(int k=0;k<n;k++)if(db(bl[k])-.691>-70)s+=bl[k],m++;double g=db(s/m)-.691-10;s=0;m=0;for(int k=0;k<n;k++)if(db(bl[k])-.691>g)s+=bl[k],m++;return db(s/m)-.691;}

int main(int c,char**v){load(v[1]);int new=v[1][0]=='n';double bar=240/126.*R,beat=bar/4;
double*C=band(0,1000,4000),*H=band(0,8000,24000),*M=band(0,250,4000);
/* quiet: windows of 20 ms, both sides together */
{int q=0;long st=0;double lo=0;for(long i=0;i+960<=N;i+=960){double p=db(pw(L[0],i,i+960)+pw(L[1],i,i+960))-3;if(p<-60){if(!q)st=i;q=1;}else if(q){printf("under -60 dB for %.2f s from bar %.2f\n",(i-st)/R,st/bar+1);q=0;}}if(q)printf("under -60 dB to the end from bar %.2f\n",st/bar+1);}
if(new){int g[]={33,34,35,36,37,38,39,40,57,58,59,60,61,62,63,64};printf("quietest 100 ms in each bar (all / 250-4k):");for(int k=0;k<16;k++){double lo=99,lm=99;for(long i=(g[k]-1)*bar;i+4800<=g[k]*bar;i+=960){lo=fmin(lo,db(pw(L[0],i,i+4800)+pw(L[1],i,i+4800))-3);lm=fmin(lm,db(pw(M,i,i+4800)));}printf(" %d: %.0f/%.0f",g[k],lo,lm);}puts("");}
/* highest points */ {double top[6]={0};long wh[6]={0};for(long i=0;i<N;i++){double x=fmax(fabs(L[0][i]),fabs(L[1][i]));int j=-1;for(int k=0;k<6;k++)if(wh[k]&&i-wh[k]<4800){j=k;break;}if(j<0){j=0;for(int k=1;k<6;k++)if(top[k]<top[j])j=k;}if(x>top[j]){top[j]=x;wh[j]=i;}}printf("highest points (dB, bar, beat):");for(int k=0;k<6;k++)printf("  %.1f at %d|%.2f",20*log10(top[k]),(int)(wh[k]/bar)+1,fmod(wh[k],bar)/beat+1);puts("");}
/* clap alone: a drum bar's beat 2 less the average of beat 2 in bars 1 and 2 */
double s[60]={0},k[60]={0};int n=0;for(int b=2;b<(new?8:16);b++)for(int w=1;w<4;w+=2){n++;for(int i=0;i<60;i++){long t=b*bar+w*beat+i*96;s[i]+=pw(C,t,t+96);}}
for(int b=0;b<2;b++)for(int w=1;w<4;w+=2)for(int i=0;i<60;i++){long t=b*bar+w*beat+i*96;k[i]+=pw(C,t,t+96)/4;}
printf("clap 1-4k, average of %d, kick taken off, each 2 ms:",n);for(int i=0;i<60;i++)printf(" %.0f",db(fmax(s[i]/n-k[i],1e-9)));puts("");
/* chord stabs: loudness and peak over 350 ms from each hit */
double at[]={1.5,4.75,9.5,12.75};int from[]={9,17,25,33,37,41,57,61};int fo[]={5,9,13};int*F=new?from:fo,nf=new?8:3;
for(int f=0;f<nf;f++){printf("stabs from bar %d, 250-4k dB / peak of all:",F[f]);for(int h=0;h<4;h++){long t=(F[f]-1)*bar+at[h]*beat;double p=0;for(long i=t;i<t+16800&&i<N;i++)p=fmax(p,fabs(L[0][i]));printf("  %.1f / %.1f",db(pw(M,t,t+16800)),20*log10(p));}
 printf("   echoes:");for(int e=1;e<5;e++){long t=(F[f]-1)*bar+(12.75+.75*e)*beat;printf(" %.1f",db(pw(M,t,t+9000)));}puts("");}
/* bass after each kick, no chord: bars 3-8 */ double*B=band(0,60,250);printf("60-250 Hz, bar 2, bass notes at .5 .75 1.5 2.75 3.5:");double bn[]={.5,.75,1.5,2.75,3.5};for(int i=0;i<5;i++){long t=bar+bn[i]*beat;printf(" %.1f",db(pw(B,t,t+5000)));}printf("  kick beats:");for(int i=0;i<4;i++){long t=bar+i*beat;printf(" %.1f",db(pw(B,t,t+5000)));}puts("");
/* metal */ if(new){double*X=band(1,1000,1300);printf("metal 1-1.3k right, bars 17-19 each beat:");for(int i=0;i<12;i++){long t=16*bar+i*beat;printf(" %.0f",db(pw(X,t,t+beat)));}printf("\n  the same in bars 9-11:");for(int i=0;i<12;i++){long t=8*bar+i*beat;printf(" %.0f",db(pw(X,t,t+beat)));}puts("");}
return 0;}