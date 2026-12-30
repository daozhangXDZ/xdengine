"""Generate three flat wax screens with brass frames and backlit botanical cutouts."""
from math import cos, sin, pi, tau
from procedural import grid, lathe, mesh, palette

palette.update(brass=([.91, .53, .20], .27, .91), bronze=([.205, .083, .035], .31, .82),
               jade=([.015, .065, .061], .26, .57), leaf=([.012, .024, .022], .8, 0))
spring = 2.03


def arch(x, r, z, radius, material):
    # Circular moulding, tangent to the two straight uprights.
    def bow(u, v):
        a, b = u*pi, v*tau
        ring = r + radius*cos(b)
        return x+ring*cos(a), spring+ring*sin(a), z+radius*sin(b)
    grid(material, 72, 12, bow)
    for sign in (-1, 1):
        lathe(material, x+sign*r, z, [(radius, .19), (radius, spring)], 16)


def pin(x, y, z, radius):
    def point(u, v):
        a, b = u*tau, (v-.5)*pi
        r = radius*cos(b)
        return x+r*cos(a), y+radius*sin(b), z-r*sin(a)
    grid('brass', 16, 8, point)


def sprig(x, y, length, tilt, count, z):
    # The stem and leaves are opaque geometry behind the panel. Only
    # their shadow reaches the camera when looking straight at the wax.
    def stem(t):
        return x+length*(tilt*t+.14*t*t), y+length*t
    def stalk(u, v):
        a, b = stem(v)
        return a+(u-.5)*.026*(1.1-v), b, z
    grid('leaf', 1, 24, stalk)
    for k in range(count):
        t = .16+.84*k/count
        a, b = stem(t)
        for sign in (-1, 1):
            angle = tilt+sign*(1.37-.85*t+.19*sin(k*9+sign))
            size = (.215+.045*sin(k*5+sign))*(1.1-.4*t)
            def blade(u, v):
                w = size*(.24*(u-.5)*sin(pi*v)**2 + .1*v*v*sign)
                return a+size*v*sin(angle)+w*cos(angle), b+size*v*cos(angle)-w*sin(angle), z
            grid('leaf', 1, 14, blade)


for i, name in enumerate(('left', 'middle', 'right')):
    x = 1.5*(i-1)
    palette[name] = ([.65, .39, .15], .49, 0)
    # One planar surface per material, with no coincident reverse shell.
    def panel(u, v):
        a = (u-.5)*pi
        return x+.605*sin(a), .195+v*(spring-.195+.605*cos(a)), 0
    grid(name, 80, 1, panel)
    arch(x, .63, 0, .053, 'bronze')
    arch(x, .625, .042, .019, 'brass')
    arch(x, .667, .016, .009, 'brass')
    arch(x, .55, .008, .006, 'brass')
    # Turned foot, two bead trims and one/two/three small brass markers.
    lathe('jade', x, 0, [(.68, 0), (.71, .04), (.71, .075), (.685, .1),
                         (.685, .18), (.715, .2), (.68, .245), (0, .245)])
    lathe('brass', x, 0, [(.71, .05), (.716, .058), (.716, .072), (.71, .08)])
    lathe('brass', x, 0, [(.713, .196), (.719, .204), (.711, .213)])
    for j in range(i+1):
        pin(x+.08*(j-i*.5), .14, .687, .02)
    for sign in (-1, 1):
        lathe('brass', x+sign*.63, 0, [(.08, .245), (.08, .29), (.062, .31), (.06, .38), (.05, .39)], 24)
        pin(x+sign*.627, spring, .054, .033)
    # An inset sun and a fan of fine rays follow the arch.
    grid('brass', 64, 10, lambda u, v: (
        x+(.178+.008*cos(tau*v))*cos(tau*u), spring+(.178+.008*cos(tau*v))*sin(tau*u), .024+.008*sin(tau*v)))
    for k in range(19):
        a = k*pi/18
        start = .20 if k % 2 == 0 else .32
        def ray(u, v):
            r = start+(.55-start)*v
            w = .009*(u-.5)
            return x+r*cos(a)-w*sin(a), spring+r*sin(a)+w*cos(a), .014
        grid('brass', 1, 1, ray)
    sprig(x-.05, .21, 1.43, -.29, 8, -.042)
    sprig(x+.09, .21, 1.04, .08, 6, -.07)
    sprig(x-.43, .21, .54, .01, 3, -.09)

mesh('amber', 'XD / build-amber.py')
