"""Generate the static footbridge, pond and lilies for the authored crossing scene."""
from math import cos, sin, pi, tau
from random import Random

from procedural import cross, grid, lathe, mesh, palette, sub, unit

rng = Random(12930)
palette.update(
    teak=([.325, .151, .057], .58, .01),
    cedar=([.435, .224, .09], .54, .01),
    oak=([.377, .184, .074], .56, .01),
    grain=([.271, .12, .044], .58, .01),
    seam=([.066, .029, .016], .68, .01),
    bronze=([.18, .084, .032], .34, .68),
    brass=([.81, .415, .117], .28, .85),
    paint=([.016, .087, .086], .43, .4),
    iron=([.031, .041, .044], .39, .68),
    rope=([.48, .29, .134], .73, 0),
    cord=([.217, .099, .041], .63, 0),
    lake=([.014, .103, .128], .265, .27),
    foam=([.08, .306, .295], .25, .1),
    lily=([.065, .203, .094], .47, .025),
    leaf=([.157, .285, .095], .58, 0),
    pink=([.92, .225, .176], .49, 0),
    cream=([1., .684, .537], .53, 0),
    red=([.78, .088, .023], .46, .03),
)


def pipe(mat, centre, radius, n=1, m=8, reference=(0, 0, 1)):
    """Sweep a round section in a local frame orthogonal to the centreline."""
    def tube(u, t):
        p = centre(t)
        tangent = unit(sub(centre(t+.001), centre(t-.001)))
        e1 = unit(cross(tangent, reference))
        e2 = cross(tangent, e1)
        return tuple(p[i]+radius*(cos(tau*u)*e1[i]+sin(tau*u)*e2[i]) for i in range(3))
    grid(mat, m, n, tube)


def plank(x, surface, half=.11):
    # The authored solid collision deck ends at y=0. A millimetre of wood veneer sits above it.
    front = .905
    grid(surface, 1, 1, lambda u, v: (x+(2*u-1)*half, .001, front*(1-2*v)))
    grid(surface, 1, 1, lambda u, v: (x+(2*u-1)*half, -.136+.137*v, front))
    grid(surface, 1, 1, lambda u, v: (x-(2*u-1)*half, -.136+.137*v, -front))
    grid('seam', 1, 1, lambda u, v: (x+half+.004*u, .0011, front*(1-2*v)))
    for k in range(8):
        start = rng.uniform(-.86, .62)
        length = min(rng.uniform(.18, 1.06), .84-start)
        def streak(u, v):
            dx = .006*sin(6*v+2*k) + .0015*sin(19*v)
            w = .0025*sin(pi*v)
            return x-.095+.026*k+dx+w*(u-.5), .0013, start+(1-v)*length
        grid('grain', 1, 7, streak)
    for z in (-.747, .747):
        lathe('iron', x, z, [(.019, .001), (.017, .004), (0, .005)], 8)
    for side in (-1, 1):
        z = side*.906
        grid('seam', 1, 1, lambda u, v: (x+half+.004*u, -.13+.132*v, z))


def post(x, z, h):
    # A turned steel post, bronze shoe and ferrules.
    lathe('paint', x, z, [(.097, -.17), (.097, .102), (.067, .137),
                          (.043, h-.127), (.066, h-.08), (.066, h), (0, h)], 16)
    lathe('bronze', x, z, [(.1, -.046), (.1, .031), (.089, .045), (.082, .119)], 16)
    for r, y in ((.102, .061), (.073, h-.088), (.068, h-.015)):
        lathe('brass', x, z, [(r, y), (r, y+.017), (r-.011, y+.021)], 16)
    lathe('brass', x, z, [(.039, h), (.056, h+.03), (.06, h+.062),
                          (.047, h+.095), (0, h+.116)], 16)


def bridge():
    for i in range(-16, 17):
        plank(.224*i, rng.choice(['teak', 'oak', 'oak', 'cedar']))
    for side in (-1, 1):
        z = side*.838
        # Front and rear arch ribs carry the full deck. Bolts follow the curve.
        for r, drop, mat in [(.065, -.16, 'paint'), (.014, -.248, 'brass')]:
            pipe(mat, lambda t: (7.1*t-3.55, drop, z), r, m=12)
        for r, drop, mat in [(.071, -.288, 'paint'), (.016, -.374, 'brass')]:
            pipe(mat, lambda t: (6.4*t-3.2, drop-1.22*(2*t-1)**2, z), r, 48, 14)
        for k in range(-5, 6):
            x = k*.465
            y = -.239-1.22*(x/3.2)**2
            lathe('bronze', x, z, [(.026, y), (.026, -.18)], 10)
            lathe('brass', x, z, [(.036, y), (.036, y+.045)], 10)
        for x in (-2.65, 2.65):
            lathe('paint', x, z, [(.25, -1.45), (.21, -.52), (.255, -.41), (.255, -.12)], 16)
            lathe('bronze', x, z, [(.258, -.5), (.258, -.41), (.254, -.393)], 16)
        positions = (-3.48, -2.52, -1.43, 1.43, 2.52, 3.48)
        for x in positions:
            h = .88 if side == -1 else (.28 if abs(x) < 2 else .59)
            post(x, z, h)
        for x0, x1 in zip(positions, positions[1:]):
            h0, h1 = ((.81, .81) if side == -1 else
                      tuple(.222 if abs(x) < 2 else .52 for x in (x0, x1)))
            # Leave a low central sight line over the near edge of the bridge.
            sag = .185 if side == -1 else .121
            def rope(t):
                return x0+(x1-x0)*t, h0+(h1-h0)*t-4*sag*t*(1-t), z
            pipe('cord', rope, .026, 26)
            for k in range(3):
                def twist(t):
                    x, y, zz = rope(t)
                    phase = tau*(t*(x1-x0)*4+k/3)
                    return x, y+.013*cos(phase), zz+.013*sin(phase)
                pipe('rope', twist, .0135, int((x1-x0)*19), 5)
            if side == -1:
                pipe('bronze', lambda t: (x0+(x1-x0)*t, .326-.14*t*(1-t), z), .012, 12)


def surface(x, z):
    return -.955 + .013*cos(3.5*x+9*z) + .014*sin(4.7*z-2.6*x) + .008*sin(9*z+x)


def ripple(x, z, radius):
    for i in range(3):
        offset = tau*i/3
        def strand(u, v):
            a = 1.34*u + offset
            r = radius+v*.012*sin(u*pi)
            px, pz = x+r*cos(a), z+r*sin(a)
            return px, surface(px, pz)+.005, pz
        grid('foam', 12, 1, strand)


def lily(x, z, r, material, angle):
    y = surface(x, z)+.023
    def pad(u, v):
        a = angle + .15 + u*(tau-.3)
        t = r*(.02+.98*v)*(1+.035*cos(7*a))
        return x+t*cos(a), y+.039*v*v*sin(3*a)+.035*v, z+t*sin(a)
    grid(material, 18, 3, pad)


def lotus(x, z, scale):
    h = surface(x, z)+.072
    for n, number in enumerate((9, 7, 5)):
        for j in range(number):
            a = tau*j/number + n*.476
            def petal(u, v):
                w = scale*.047*(2*u-1)*sin(v*pi)**2
                d = scale*(.027+v*(.147-n*.057))
                y = h+scale*(v*v*.095+v*.038*n+.018*(2*u-1)**2*sin(v*pi))
                return x+d*cos(a)-w*sin(a), y, z+d*sin(a)+w*cos(a)
            grid('pink' if n == 0 else 'cream', 3, 5, petal)
    lathe('brass', x, z, [(.045*scale, h), (.038*scale, h+.111*scale), (0, h+.12*scale)], 12)


def pond():
    grid('lake', 127, 123, lambda u, v: (36*u-21, surface(36*u-21, 4-29*v), 4-29*v))
    for x, z in ((-2.43, 1.36), (-1.72, 1.89), (2.14, .54),
                 (-6.35, -4.3), (-4.24, -6.95), (-8.08, -7.19), (-8.85, -12.76),
                 (2.13, -5.53), (1.29, -8.1), (.89, -10.32), (-2.91, -15.2)):
        s = rng.uniform(.84, 1.26)
        lily(x, z, s*.234, 'leaf', rng.random()*tau)
        for j in range(6):
            angle = tau*j/6
            d = s*rng.uniform(.41, .77)
            lily(x+d*cos(angle), z+d*sin(angle), s*rng.uniform(.117, .221),
                 rng.choice(['lily', 'leaf']), angle+1.52)
        lotus(x+.1, z+.076, s)
        ripple(x, z, .93*s)
    for x in (-2.65, 2.65):
        for z in (-.838, .838):
            ripple(x, z, .302)
            ripple(x, z, .427)


bridge()
pond()
mesh('crossing', 'XD / build-crossing.py')
