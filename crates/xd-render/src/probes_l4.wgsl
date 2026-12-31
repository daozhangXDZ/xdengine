// Real degree-four terms, paired with quadrature::fourth.
fn evaluate_fourth(d:vec3f,c:array<vec4f,9>)->vec3f {
    let a=d.x*d.x;
    let b=d.y*d.y;
    let z=d.z*d.z;
    let m1=7.*z-3.;
    let m2=7.*z-1.;
    return (c[0]*((35.*z*z-30.*z+3.)*.125)+
        c[1]*(d.x*d.z*m1)+c[2]*(d.y*d.z*m1)+
        c[3]*((a-b)*m2)+c[4]*(2.*d.x*d.y*m2)+
        c[5]*(d.z*d.x*(a-3.*b))+c[6]*(d.z*d.y*(3.*a-b))+
        c[7]*(a*a-6.*a*b+b*b)+c[8]*(4.*d.x*d.y*(a-b))).rgb;
}
