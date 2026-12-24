// SPDX-License-Identifier: GPL-3.0-only
#include "../frames.c"
#include <assert.h>

int main(void)
{
    assert(renderer_ok("freedreno", "FD618"));
    assert(!renderer_ok("freedreno", "FD619"));
    assert(!renderer_ok("other", "FD618"));
    assert(!renderer_ok("Mesa", "softpipe"));
    assert(!renderer_ok("Mesa", "llvmpipe (LLVM)"));
    assert(!renderer_ok("Mesa", "swrast"));
    assert(!renderer_ok(NULL, NULL));
    assert(!check_frame(0, STRIDE - 4));

    EGLDisplay dpy = eglGetPlatformDisplay(EGL_PLATFORM_SURFACELESS_MESA, NULL, NULL);
    assert(dpy != EGL_NO_DISPLAY);
    assert(!run(dpy));
    // Exercise the real shaders separately under host software GL.
    EGLConfig cfg;
    EGLint n;
    EGLint attrs[] = { EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
                       EGL_SURFACE_TYPE, 0, EGL_NONE };
    EGLint version[] = { EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE };
    assert(eglChooseConfig(dpy, attrs, &cfg, 1, &n) && n == 1);
    EGLContext ctx = eglCreateContext(dpy, cfg, EGL_NO_CONTEXT, version);
    assert(ctx != EGL_NO_CONTEXT);
    assert(eglMakeCurrent(dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, ctx));
    const char *name = (const char *)glGetString(GL_RENDERER);
    assert(name && (strstr(name, "llvmpipe") || strstr(name, "softpipe")));
    assert(draw());
    // Both reference patches survive these corruptions.
    unsigned char *tip = pixels + 192 * STRIDE + 128 * 4;
    memcpy(tip, expected[0][0], 4);
    assert(!check_frame(1, STRIDE));
    memcpy(tip, expected[1][0], 4);
    unsigned char *corner = pixels + sizeof(pixels) - 4;
    memset(corner, 0xa5, 4);
    assert(!check_frame(1, STRIDE));
    memcpy(corner, expected[1][1], 4);
    // The asymmetric triangle must catch reversed row order.
    for (int pass = 0; pass < 2; pass++) {
        unsigned char row[STRIDE];
        for (int y = 0; y < SIDE / 2; y++) {
            unsigned char *lo = pixels + y * STRIDE;
            unsigned char *hi = pixels + (SIDE - 1 - y) * STRIDE;
            memcpy(row, lo, STRIDE);
            memcpy(lo, hi, STRIDE);
            memcpy(hi, row, STRIDE);
        }
        assert(check_frame(1, STRIDE) == pass);
    }
    pixels[94 * STRIDE + 126 * 4] = 127;
    assert(!check_frame(1, STRIDE));
    memcpy(&pixels[94 * STRIDE + 126 * 4], expected[1][0], 4);
    memcpy(&pixels[10 * STRIDE + 10 * 4], expected[0][1], 4);
    assert(!check_frame(1, STRIDE));
    assert(eglMakeCurrent(dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT));
    assert(eglDestroyContext(dpy, ctx));
    assert(eglTerminate(dpy));
}
