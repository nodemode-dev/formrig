import { ShaderChunk } from 'three';
import { RAMP_STEPS } from './ramp';

export const DQ_WIDTH = 768;
export const DQ_PER_ROW = 256;
export const DATA_WIDTH = 512;

const COMMON = /* glsl */`
vec4 dfQmul( vec4 a, vec4 b ) {
	return vec4( a.w * b.xyz + b.w * a.xyz + cross( a.xyz, b.xyz ), a.w * b.w - dot( a.xyz, b.xyz ) );
}

vec3 dfQrot( vec4 q, vec3 v ) {
	return v + 2.0 * cross( q.xyz, cross( q.xyz, v ) + q.w * v );
}

void dfDqFetch( highp sampler2D tex, float bone, out vec4 r, out vec4 d, out float flag ) {
	int b = int( bone );
	ivec2 c = ivec2( ( b & ${DQ_PER_ROW - 1} ) * 3, b >> 8 );
	r = texelFetch( tex, c, 0 );
	d = texelFetch( tex, c + ivec2( 1, 0 ), 0 );
	flag = texelFetch( tex, c + ivec2( 2, 0 ), 0 ).x;
}

void dfDqBlend( highp sampler2D tex, vec4 idx, vec4 wt, out vec4 R, out vec3 T, out float scaled ) {
	R = vec4( 0.0, 0.0, 0.0, 1.0 );
	T = vec3( 0.0 );
	scaled = 0.0;
	float best = 0.0;
	int lead = -1;
	for ( int k = 0; k < 4; k ++ ) {
		if ( wt[ k ] > 0.0 && wt[ k ] >= best ) {
			best = wt[ k ];
			lead = k;
		}
	}
	if ( lead < 0 ) return;
	vec4 pr, pd;
	float pf;
	dfDqFetch( tex, idx[ lead ], pr, pd, pf );
	vec4 sr = vec4( 0.0 );
	vec4 sd = vec4( 0.0 );
	float flagSum = 0.0;
	float wsum = 0.0;
	for ( int k = 0; k < 4; k ++ ) {
		if ( wt[ k ] <= 0.0 ) continue;
		vec4 qr, qd;
		float f;
		dfDqFetch( tex, idx[ k ], qr, qd, f );
		float s = dot( pr, qr ) < 0.0 ? - wt[ k ] : wt[ k ];
		sr += qr * s;
		sd += qd * s;
		flagSum += f * wt[ k ];
		wsum += wt[ k ];
	}
	float n = length( sr );
	if ( n < 1e-9 ) return;
	sr /= n;
	sd /= n;
	R = sr;
	T = 2.0 * dfQmul( sd, vec4( - sr.xyz, sr.w ) ).xyz;
	scaled = flagSum / wsum;
}
`;

const BONE = /* glsl */`
mat4 dfBone( highp sampler2D tex, const in float i ) {
	int size = textureSize( tex, 0 ).x;
	int j = int( i ) * 4;
	int x = j % size;
	int y = j / size;
	vec4 v1 = texelFetch( tex, ivec2( x, y ), 0 );
	vec4 v2 = texelFetch( tex, ivec2( x + 1, y ), 0 );
	vec4 v3 = texelFetch( tex, ivec2( x + 2, y ), 0 );
	vec4 v4 = texelFetch( tex, ivec2( x + 3, y ), 0 );
	return mat4( v1, v2, v3, v4 );
}
`;

const PARS = /* glsl */`
varying float vHeat;

#ifdef USE_SKINNING

	uniform float uDeformMode;
	uniform float uHasScale;
	uniform float uHeatOn;
	uniform highp sampler2D uDqTex;
	uniform highp sampler2D uDmPos;
	uniform highp sampler2D uDmT;
	uniform highp sampler2D uDmN;
	uniform highp sampler2D uHeatTex;
	attribute float aWeld;
	attribute vec3 aDelta;
	attribute vec3 aNLocal;

	${COMMON}

	ivec2 dfWeld( highp sampler2D tex ) {
		int w = int( aWeld + 0.5 );
		int tw = textureSize( tex, 0 ).x;
		return ivec2( w % tw, w / tw );
	}

#endif
`;

const BASE = /* glsl */`
#ifdef USE_SKINNING

	mat4 boneMatX = mat4( 1.0 );
	mat4 boneMatY = mat4( 1.0 );
	mat4 boneMatZ = mat4( 1.0 );
	mat4 boneMatW = mat4( 1.0 );
	bool dfLinear = uDeformMode < 0.5 || ( uDeformMode < 1.5 && uHasScale > 0.5 );
	if ( dfLinear ) {
		boneMatX = getBoneMatrix( skinIndex.x );
		boneMatY = getBoneMatrix( skinIndex.y );
		boneMatZ = getBoneMatrix( skinIndex.z );
		boneMatW = getBoneMatrix( skinIndex.w );
	}
	vec4 dfQ = vec4( 0.0, 0.0, 0.0, 1.0 );
	vec3 dfT = vec3( 0.0 );
	float dfScaled = 0.0;
	vec3 dfP = vec3( 0.0 );
	vec3 dfTan = vec3( 1.0, 0.0, 0.0 );
	vec3 dfNor = vec3( 0.0, 1.0, 0.0 );
	if ( uDeformMode > 0.5 && uDeformMode < 1.5 ) {
		dfDqBlend( uDqTex, skinIndex, skinWeight, dfQ, dfT, dfScaled );
	} else if ( uDeformMode > 1.5 ) {
		dfP = texelFetch( uDmPos, dfWeld( uDmPos ), 0 ).xyz;
		dfTan = texelFetch( uDmT, dfWeld( uDmT ), 0 ).xyz;
		dfNor = texelFetch( uDmN, dfWeld( uDmN ), 0 ).xyz;
	}
	vHeat = uHeatOn > 0.5 ? texelFetch( uHeatTex, dfWeld( uHeatTex ), 0 ).x : 0.0;

#else

	vHeat = 0.0;

#endif
`;

const NORMAL = /* glsl */`
#ifdef USE_SKINNING

	vec3 dfObjN = objectNormal;
	#ifdef USE_TANGENT
		vec3 dfObjT = objectTangent;
	#endif
	if ( dfLinear ) {
		${ShaderChunk.skinnormal_vertex}
	}
	if ( uDeformMode > 0.5 && uDeformMode < 1.5 ) {
		vec3 dqN = ( bindMatrixInverse * vec4( dfQrot( dfQ, ( bindMatrix * vec4( dfObjN, 0.0 ) ).xyz ), 0.0 ) ).xyz;
		objectNormal = dfLinear ? mix( dqN, objectNormal, dfScaled ) : dqN;
		#ifdef USE_TANGENT
			vec3 dqTn = ( bindMatrixInverse * vec4( dfQrot( dfQ, ( bindMatrix * vec4( dfObjT, 0.0 ) ).xyz ), 0.0 ) ).xyz;
			objectTangent = dfLinear ? mix( dqTn, objectTangent, dfScaled ) : dqTn;
		#endif
	} else if ( uDeformMode > 1.5 ) {
		objectNormal = ( bindMatrixInverse * vec4( dfTan * aNLocal.x + cross( dfNor, dfTan ) * aNLocal.y + dfNor * aNLocal.z, 0.0 ) ).xyz;
	}

#endif
`;

const POSITION = /* glsl */`
#ifdef USE_SKINNING

	vec3 dfRest = transformed;
	if ( dfLinear ) {
		${ShaderChunk.skinning_vertex}
	}
	if ( uDeformMode > 0.5 && uDeformMode < 1.5 ) {
		vec3 dqP = ( bindMatrixInverse * vec4( dfQrot( dfQ, ( bindMatrix * vec4( dfRest, 1.0 ) ).xyz ) + dfT, 1.0 ) ).xyz;
		transformed = dfLinear ? mix( dqP, transformed, dfScaled ) : dqP;
	} else if ( uDeformMode > 1.5 ) {
		transformed = ( bindMatrixInverse * vec4( dfP + dfTan * aDelta.x + cross( dfNor, dfTan ) * aDelta.y + dfNor * aDelta.z, 1.0 ) ).xyz;
	}

#endif
`;

const FRAGMENT_PARS = /* glsl */`
varying float vHeat;
uniform float uHeatOn;
uniform float uHeatRange;
uniform float uHeatMix;
uniform vec3 uRamp[ ${RAMP_STEPS} ];

vec3 dfRamp( float e ) {
	float x = clamp( e / uHeatRange * 0.5 + 0.5, 0.0, 1.0 ) * ${(RAMP_STEPS - 1).toFixed(1)};
	int i = int( min( floor( x ), ${(RAMP_STEPS - 2).toFixed(1)} ) );
	return mix( uRamp[ i ], uRamp[ i + 1 ], x - float( i ) );
}

void main() {`;

const FRAGMENT_HEAT = /* glsl */`#include <color_fragment>
	if ( uHeatOn > 0.5 ) diffuseColor.rgb = mix( diffuseColor.rgb, dfRamp( vHeat ), uHeatMix );`;

export function patchVertex(src: string): string {
  return src
    .replace('#include <skinning_pars_vertex>', `#include <skinning_pars_vertex>\n${PARS}`)
    .replace('#include <skinbase_vertex>', BASE)
    .replace('#include <skinnormal_vertex>', NORMAL)
    .replace('#include <skinning_vertex>', POSITION);
}

export function patchFragment(src: string): string {
  return src.replace('void main() {', FRAGMENT_PARS).replace('#include <color_fragment>', FRAGMENT_HEAT);
}

const HEAD = /* glsl */`
precision highp float;
precision highp int;
precision highp sampler2D;
`;

export const PASS_VERTEX = /* glsl */`
in vec3 position;
void main() {
	gl_Position = vec4( position.xy, 0.0, 1.0 );
}
`;

const INDEX = /* glsl */`
uniform float uCount;
uniform float uWidth;

int dfId() {
	ivec2 p = ivec2( gl_FragCoord.xy );
	return p.y * int( uWidth ) + p.x;
}

ivec2 dfAt( int id ) {
	int w = int( uWidth );
	return ivec2( id % w, id / w );
}

vec4 dfGet( highp sampler2D s, int id ) {
	return texelFetch( s, dfAt( id ), 0 );
}

int dfNeighbour( highp sampler2D list, int k ) {
	vec4 t = texelFetch( list, dfAt( k >> 2 ), 0 );
	return int( t[ k & 3 ] + 0.5 );
}
`;

export const PASS_SKIN = /* glsl */`${HEAD}
uniform sampler2D tPos;
uniform sampler2D tNrm;
uniform sampler2D tIdx;
uniform sampler2D tWgt;
uniform sampler2D boneTexture;
uniform sampler2D uDqTex;
uniform float uMode;
uniform float uHasScale;
${INDEX}
${COMMON}
${BONE}
layout( location = 0 ) out highp vec4 oPos;
layout( location = 1 ) out highp vec4 oNrm;

void main() {
	int id = dfId();
	if ( float( id ) >= uCount ) {
		oPos = vec4( 0.0 );
		oNrm = vec4( 0.0, 1.0, 0.0, 0.0 );
		return;
	}
	vec3 v = dfGet( tPos, id ).xyz;
	vec3 n = dfGet( tNrm, id ).xyz;
	vec4 idx = dfGet( tIdx, id );
	vec4 wt = dfGet( tWgt, id );
	vec3 lp = v;
	vec3 ln = n;
	bool lin = uMode < 0.5 || uHasScale > 0.5;
	if ( lin && ( wt.x + wt.y + wt.z + wt.w ) > 1e-9 ) {
		mat4 bx = dfBone( boneTexture, idx.x );
		mat4 by = dfBone( boneTexture, idx.y );
		mat4 bz = dfBone( boneTexture, idx.z );
		mat4 bw = dfBone( boneTexture, idx.w );
		vec4 s = vec4( 0.0 );
		s += bx * vec4( v, 1.0 ) * wt.x;
		s += by * vec4( v, 1.0 ) * wt.y;
		s += bz * vec4( v, 1.0 ) * wt.z;
		s += bw * vec4( v, 1.0 ) * wt.w;
		lp = s.xyz;
		mat4 sm = mat4( 0.0 );
		sm += wt.x * bx;
		sm += wt.y * by;
		sm += wt.z * bz;
		sm += wt.w * bw;
		ln = ( sm * vec4( n, 0.0 ) ).xyz;
	}
	if ( uMode > 0.5 ) {
		vec4 R;
		vec3 T;
		float scaled;
		dfDqBlend( uDqTex, idx, wt, R, T, scaled );
		vec3 dp = dfQrot( R, v ) + T;
		vec3 dn = dfQrot( R, n );
		lp = lin ? mix( dp, lp, scaled ) : dp;
		ln = lin ? mix( dn, ln, scaled ) : dn;
	}
	oPos = vec4( lp, 1.0 );
	oNrm = vec4( length( ln ) > 0.0 ? normalize( ln ) : n, 0.0 );
}
`;

export const PASS_SMOOTH = /* glsl */`${HEAD}
uniform sampler2D tSrc;
uniform sampler2D tNbr;
uniform sampler2D tList;
uniform float uStep;
${INDEX}
layout( location = 0 ) out highp vec4 oOut;

void main() {
	int id = dfId();
	if ( float( id ) >= uCount ) {
		oOut = vec4( 0.0 );
		return;
	}
	vec4 cur = dfGet( tSrc, id );
	vec4 nb = dfGet( tNbr, id );
	int off = int( nb.x + 0.5 );
	int cnt = int( nb.y + 0.5 );
	if ( cnt == 0 ) {
		oOut = cur;
		return;
	}
	vec3 sum = vec3( 0.0 );
	for ( int k = 0; k < cnt; k ++ ) {
		sum += dfGet( tSrc, dfNeighbour( tList, off + k ) ).xyz;
	}
	vec3 mean = sum / float( cnt );
	oOut = vec4( cur.xyz * ( 1.0 - uStep ) + mean * uStep, 1.0 );
}
`;

export const PASS_FRAME = /* glsl */`${HEAD}
uniform sampler2D tSrc;
uniform sampler2D tNbr;
uniform sampler2D tList;
uniform sampler2D tTri;
uniform sampler2D tDelta;
${INDEX}
layout( location = 0 ) out highp vec4 oSp;
layout( location = 1 ) out highp vec4 oT;
layout( location = 2 ) out highp vec4 oN;
layout( location = 3 ) out highp vec4 oFinal;

vec3 dfOrtho( vec3 n ) {
	float sgn = n.z >= 0.0 ? 1.0 : - 1.0;
	float a = - 1.0 / ( sgn + n.z );
	float b = n.x * n.y * a;
	return vec3( b, sgn + n.y * n.y * a, - n.y );
}

void main() {
	int id = dfId();
	if ( float( id ) >= uCount ) {
		oSp = vec4( 0.0 );
		oT = vec4( 1.0, 0.0, 0.0, 0.0 );
		oN = vec4( 0.0, 1.0, 0.0, 0.0 );
		oFinal = vec4( 0.0 );
		return;
	}
	vec3 s = dfGet( tSrc, id ).xyz;
	vec4 nb = dfGet( tNbr, id );
	int off = int( nb.x + 0.5 );
	int cnt = int( nb.y + 0.5 );
	int toff = int( nb.z + 0.5 );
	int tcnt = int( nb.w + 0.5 );
	vec3 acc = vec3( 0.0 );
	for ( int k = 0; k < tcnt; k ++ ) {
		vec3 e = dfGet( tTri, toff + k ).xyz;
		vec3 pa = dfGet( tSrc, int( e.x + 0.5 ) ).xyz;
		vec3 pb = dfGet( tSrc, int( e.y + 0.5 ) ).xyz;
		vec3 pc = dfGet( tSrc, int( e.z + 0.5 ) ).xyz;
		acc += cross( pb - pa, pc - pa );
	}
	float nl = length( acc );
	vec3 n = nl > 0.0 ? acc / nl : vec3( 0.0, 1.0, 0.0 );
	vec3 edge = cnt > 0 ? dfGet( tSrc, dfNeighbour( tList, off ) ).xyz - s : vec3( 1.0, 0.0, 0.0 );
	vec3 tv = edge - n * dot( n, edge );
	float tl = length( tv );
	vec3 tg = tl > 0.0 ? tv / tl : dfOrtho( n );
	vec3 bg = cross( n, tg );
	vec3 d = dfGet( tDelta, id ).xyz;
	oSp = vec4( s, 1.0 );
	oT = vec4( tg, 0.0 );
	oN = vec4( n, 0.0 );
	oFinal = vec4( s + tg * d.x + bg * d.y + n * d.z, 1.0 );
}
`;

export const PASS_HEAT = /* glsl */`${HEAD}
uniform sampler2D tPose;
uniform sampler2D tPos;
uniform sampler2D tNbr;
uniform sampler2D tList;
${INDEX}
layout( location = 0 ) out highp vec4 oHeat;

void main() {
	int id = dfId();
	if ( float( id ) >= uCount ) {
		oHeat = vec4( 0.0 );
		return;
	}
	vec4 nb = dfGet( tNbr, id );
	int off = int( nb.x + 0.5 );
	int cnt = int( nb.y + 0.5 );
	vec3 p = dfGet( tPose, id ).xyz;
	vec3 r = dfGet( tPos, id ).xyz;
	float sum = 0.0;
	float used = 0.0;
	for ( int k = 0; k < cnt; k ++ ) {
		int j = dfNeighbour( tList, off + k );
		float r0 = length( r - dfGet( tPos, j ).xyz );
		if ( r0 > 1e-9 ) {
			sum += length( p - dfGet( tPose, j ).xyz ) / r0;
			used += 1.0;
		}
	}
	float ratio = used > 0.0 ? max( sum / used, 1e-6 ) : 1.0;
	oHeat = vec4( log2( ratio ), 0.0, 0.0, 1.0 );
}
`;

export const PASS_RESOLVE = /* glsl */`${HEAD}
uniform sampler2D tRep;
uniform sampler2D tSp;
uniform sampler2D tT;
uniform sampler2D tN;
uniform sampler2D tDelta;
uniform sampler2D tNLocal;
${INDEX}
layout( location = 0 ) out highp vec4 oPos;
layout( location = 1 ) out highp vec4 oNrm;

void main() {
	int id = dfId();
	if ( float( id ) >= uCount ) {
		oPos = vec4( 0.0 );
		oNrm = vec4( 0.0 );
		return;
	}
	int rep = int( dfGet( tRep, id ).x + 0.5 );
	vec3 sp = dfGet( tSp, rep ).xyz;
	vec3 t = dfGet( tT, rep ).xyz;
	vec3 n = dfGet( tN, rep ).xyz;
	vec3 b = cross( n, t );
	vec3 d = dfGet( tDelta, id ).xyz;
	vec3 nl = dfGet( tNLocal, id ).xyz;
	oPos = vec4( sp + t * d.x + b * d.y + n * d.z, 1.0 );
	oNrm = vec4( t * nl.x + b * nl.y + n * nl.z, 0.0 );
}
`;
