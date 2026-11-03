import { ShaderChunk } from 'three';
import { RAMP_STEPS } from './ramp';

export const DQ_WIDTH = 768;
export const DQ_PER_ROW = 256;
export const DATA_WIDTH = 512;
export const OMEGA_WIDTH = 2048;
const SWEEPS = 5;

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
	if ( wt[ 0 ] <= 0.0 ) return;
	vec4 pr, pd;
	float pf;
	dfDqFetch( tex, idx[ 0 ], pr, pd, pf );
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

const HORN = /* glsl */`
vec4 dfHorn( vec3 c0, vec3 c1, vec3 c2 ) {
	float a[ 16 ] = float[ 16 ](
		c0.x + c1.y + c2.z, c1.z - c2.y, c2.x - c0.z, c0.y - c1.x,
		c1.z - c2.y, c0.x - c1.y - c2.z, c0.y + c1.x, c2.x + c0.z,
		c2.x - c0.z, c0.y + c1.x, - c0.x + c1.y - c2.z, c1.z + c2.y,
		c0.y - c1.x, c2.x + c0.z, c1.z + c2.y, - c0.x - c1.y + c2.z );
	float mx = 0.0;
	for ( int i = 0; i < 16; i ++ ) mx = max( mx, abs( a[ i ] ) );
	if ( mx < 1e-30 ) return vec4( 0.0, 0.0, 0.0, 1.0 );
	for ( int i = 0; i < 16; i ++ ) a[ i ] /= mx;
	float v[ 16 ] = float[ 16 ]( 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0 );
	for ( int sweep = 0; sweep < ${SWEEPS}; sweep ++ ) {
		for ( int p = 0; p < 3; p ++ ) {
			for ( int q = p + 1; q < 4; q ++ ) {
				float apq = a[ p * 4 + q ];
				if ( abs( apq ) < 1e-12 ) continue;
				float tau = ( a[ q * 4 + q ] - a[ p * 4 + p ] ) / ( 2.0 * apq );
				float t = ( tau >= 0.0 ? 1.0 : - 1.0 ) / ( abs( tau ) + sqrt( 1.0 + tau * tau ) );
				float c = 1.0 / sqrt( 1.0 + t * t );
				float s = t * c;
				for ( int k = 0; k < 4; k ++ ) {
					float x = a[ k * 4 + p ];
					float y = a[ k * 4 + q ];
					a[ k * 4 + p ] = c * x - s * y;
					a[ k * 4 + q ] = s * x + c * y;
				}
				for ( int k = 0; k < 4; k ++ ) {
					float x = a[ p * 4 + k ];
					float y = a[ q * 4 + k ];
					a[ p * 4 + k ] = c * x - s * y;
					a[ q * 4 + k ] = s * x + c * y;
				}
				for ( int k = 0; k < 4; k ++ ) {
					float x = v[ k * 4 + p ];
					float y = v[ k * 4 + q ];
					v[ k * 4 + p ] = c * x - s * y;
					v[ k * 4 + q ] = s * x + c * y;
				}
			}
		}
	}
	int best = 0;
	for ( int k = 1; k < 4; k ++ ) {
		if ( a[ k * 5 ] > a[ best * 5 ] ) best = k;
	}
	return normalize( vec4( v[ 4 + best ], v[ 8 + best ], v[ 12 + best ], v[ best ] ) );
}
`;

const PARS = /* glsl */`
varying float vHeat;

#ifdef USE_SKINNING

	uniform float uDeformMode;
	uniform float uHasScale;
	uniform float uDqMask;
	uniform float uHeatOn;
	uniform highp sampler2D uDqTex;
	uniform highp sampler2D uDmPos;
	uniform highp sampler2D uDmR;
	uniform highp sampler2D uHeatTex;
	attribute float aWeld;
	attribute vec3 aDelta;
	attribute vec3 aNLocal;
	attribute vec4 aDqIdx;
	attribute vec4 aDqWgt;
	attribute float aDqMask;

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
	bool dfMasked = uDeformMode > 0.5 && uDeformMode < 1.5 && uDqMask > 0.5;
	bool dfLinear = uDeformMode < 0.5 || ( uDeformMode < 1.5 && ( uHasScale > 0.5 || dfMasked ) );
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
	vec4 dfRq = vec4( 0.0, 0.0, 0.0, 1.0 );
	if ( uDeformMode > 0.5 && uDeformMode < 1.5 ) {
		dfDqBlend( uDqTex, aDqIdx, aDqWgt, dfQ, dfT, dfScaled );
	} else if ( uDeformMode > 1.5 ) {
		dfP = texelFetch( uDmPos, dfWeld( uDmPos ), 0 ).xyz;
		dfRq = texelFetch( uDmR, dfWeld( uDmR ), 0 );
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
		objectNormal = dfMasked ? mix( objectNormal, dqN, aDqMask * ( 1.0 - dfScaled ) ) : ( dfLinear ? mix( dqN, objectNormal, dfScaled ) : dqN );
		#ifdef USE_TANGENT
			vec3 dqTn = ( bindMatrixInverse * vec4( dfQrot( dfQ, ( bindMatrix * vec4( dfObjT, 0.0 ) ).xyz ), 0.0 ) ).xyz;
			objectTangent = dfMasked ? mix( objectTangent, dqTn, aDqMask * ( 1.0 - dfScaled ) ) : ( dfLinear ? mix( dqTn, objectTangent, dfScaled ) : dqTn );
		#endif
	} else if ( uDeformMode > 1.5 ) {
		objectNormal = ( bindMatrixInverse * vec4( dfQrot( dfRq, aNLocal ), 0.0 ) ).xyz;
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
		transformed = dfMasked ? mix( transformed, dqP, aDqMask * ( 1.0 - dfScaled ) ) : ( dfLinear ? mix( dqP, transformed, dfScaled ) : dqP );
	} else if ( uDeformMode > 1.5 ) {
		vec3 dfOff = ( bindMatrix * vec4( dfRest - position, 0.0 ) ).xyz;
		transformed = ( bindMatrixInverse * vec4( dfP + dfQrot( dfRq, aDelta + dfOff ), 1.0 ) ).xyz;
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
precision highp sampler2DArray;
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

export const MORPH_ACTIVE = 32;

export const PASS_MORPH = /* glsl */`${HEAD}
uniform sampler2D tPos;
uniform sampler2D tNrm;
uniform sampler2DArray tMorph;
uniform sampler2DArray tMorphN;
uniform float uActive;
uniform float uHasN;
uniform float uMorphIdx[ ${MORPH_ACTIVE} ];
uniform float uMorphW[ ${MORPH_ACTIVE} ];
${INDEX}
layout( location = 0 ) out highp vec4 oPos;
layout( location = 1 ) out highp vec4 oNrm;
layout( location = 2 ) out highp vec4 oOff;

void main() {
	int id = dfId();
	if ( float( id ) >= uCount ) {
		oPos = vec4( 0.0 );
		oNrm = vec4( 0.0, 1.0, 0.0, 0.0 );
		oOff = vec4( 0.0 );
		return;
	}
	vec3 v = dfGet( tPos, id ).xyz;
	vec3 n = dfGet( tNrm, id ).xyz;
	ivec2 c = dfAt( id );
	vec3 off = vec3( 0.0 );
	vec3 noff = vec3( 0.0 );
	int count = int( uActive + 0.5 );
	for ( int k = 0; k < ${MORPH_ACTIVE}; k ++ ) {
		if ( k >= count ) break;
		int layer = int( uMorphIdx[ k ] + 0.5 );
		off += texelFetch( tMorph, ivec3( c, layer ), 0 ).xyz * uMorphW[ k ];
		if ( uHasN > 0.5 ) noff += texelFetch( tMorphN, ivec3( c, layer ), 0 ).xyz * uMorphW[ k ];
	}
	vec3 nn = n + noff;
	oPos = vec4( v + off, 1.0 );
	oNrm = vec4( length( nn ) > 0.0 ? normalize( nn ) : n, 0.0 );
	oOff = vec4( off, 0.0 );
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
uniform float uUseMask;
uniform sampler2D tMask;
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
	bool masked = uMode > 0.5 && uUseMask > 0.5;
	bool lin = uMode < 0.5 || uHasScale > 0.5 || masked;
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
		if ( masked ) {
			float m = dfGet( tMask, id ).x * ( 1.0 - scaled );
			lp = mix( lp, dp, m );
			ln = mix( ln, dn, m );
		} else {
			lp = lin ? mix( dp, lp, scaled ) : dp;
			ln = lin ? mix( dn, ln, scaled ) : dn;
		}
	}
	oPos = vec4( lp, 1.0 );
	oNrm = vec4( length( ln ) > 0.0 ? normalize( ln ) : n, 0.0 );
}
`;

export const PASS_DDM = /* glsl */`${HEAD}
uniform sampler2D tOmega;
uniform sampler2D tSm;
uniform sampler2D tDelta;
uniform sampler2D tOff;
uniform float uHasOff;
uniform sampler2D boneTexture;
uniform float uKeep;
${INDEX}
${COMMON}
${BONE}
${HORN}
layout( location = 0 ) out highp vec4 oQ;
layout( location = 1 ) out highp vec4 oR;
layout( location = 2 ) out highp vec4 oFinal;

vec4 dfOmega( int k ) {
	int w = textureSize( tOmega, 0 ).x;
	return texelFetch( tOmega, ivec2( k % w, k / w ), 0 );
}

void main() {
	int id = dfId();
	if ( float( id ) >= uCount ) {
		oQ = vec4( 0.0 );
		oR = vec4( 0.0, 0.0, 0.0, 1.0 );
		oFinal = vec4( 0.0 );
		return;
	}
	vec3 p = dfGet( tSm, id ).xyz;
	vec3 d = dfGet( tDelta, id ).xyz;
	if ( uHasOff > 0.5 ) d += dfGet( tOff, id ).xyz;
	int keep = int( uKeep + 0.5 );
	vec3 c0 = vec3( 0.0 );
	vec3 c1 = vec3( 0.0 );
	vec3 c2 = vec3( 0.0 );
	vec3 q = vec3( 0.0 );
	float used = 0.0;
	for ( int k = 0; k < keep; k ++ ) {
		int base = ( id * keep + k ) * 3;
		vec4 t2 = dfOmega( base + 2 );
		if ( t2.z == 0.0 ) continue;
		vec4 t0 = dfOmega( base );
		vec4 t1 = dfOmega( base + 1 );
		mat4 m = dfBone( boneTexture, t0.x );
		vec3 x = m[ 0 ].xyz;
		vec3 y = m[ 1 ].xyz;
		vec3 z = m[ 2 ].xyz;
		vec3 t = m[ 3 ].xyz + x * p.x + y * p.y + z * p.z;
		float a11 = t0.y;
		float a12 = t0.z;
		float a13 = t0.w;
		float a22 = t1.x;
		float a23 = t1.y;
		float a33 = t1.z;
		float b1 = t1.w;
		float b2 = t2.x;
		float b3 = t2.y;
		c0 += x * a11 + y * a12 + z * a13 + t * b1;
		c1 += x * a12 + y * a22 + z * a23 + t * b2;
		c2 += x * a13 + y * a23 + z * a33 + t * b3;
		q += x * b1 + y * b2 + z * b3 + t * t2.z;
		used += 1.0;
	}
	if ( used < 0.5 ) {
		oQ = vec4( p, 1.0 );
		oR = vec4( 0.0, 0.0, 0.0, 1.0 );
		oFinal = vec4( p + d, 1.0 );
		return;
	}
	vec4 r = dfHorn( c0, c1, c2 );
	oQ = vec4( q, 1.0 );
	oR = r;
	oFinal = vec4( q + dfQrot( r, d ), 1.0 );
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
uniform sampler2D tQ;
uniform sampler2D tR;
uniform sampler2D tDelta;
uniform sampler2D tNLocal;
uniform sampler2D tOff;
uniform float uHasOff;
${INDEX}
${COMMON}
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
	vec3 q = dfGet( tQ, rep ).xyz;
	vec4 r = dfGet( tR, rep );
	vec3 d = dfGet( tDelta, id ).xyz;
	if ( uHasOff > 0.5 ) d += dfGet( tOff, id ).xyz;
	oPos = vec4( q + dfQrot( r, d ), 1.0 );
	oNrm = vec4( dfQrot( r, dfGet( tNLocal, id ).xyz ), 0.0 );
}
`;
