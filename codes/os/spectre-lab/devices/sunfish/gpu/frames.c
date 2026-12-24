// SPDX-License-Identifier: GPL-3.0-only
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <gbm.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <string.h>

enum { SIDE = 256, STRIDE = SIDE * 4 };
static unsigned char pixels[SIDE * STRIDE];
static const unsigned char expected[2][2][4] = {
    {{255,0,0,255}, {0,0,0,255}},
    {{0,255,0,255}, {0,0,255,255}},
};

static int renderer_ok(const char *vendor, const char *renderer)
{
    if (!vendor || !renderer)
        return 0;
    printf("vendor=%s renderer=%s\n", vendor, renderer);
    if (strstr(renderer, "llvmpipe") || strstr(renderer, "softpipe") ||
        strstr(renderer, "swrast")) {
        puts("result=software_renderer");
        return 0;
    }
    if (strcmp(vendor, "freedreno") || strcmp(renderer, "FD618")) {
        puts("result=unknown_renderer");
        return 0;
    }
    return 1;
}

// GL pack order starts at the lower left. Test pixel centers in half-pixel units.
static int check_frame(unsigned frame, size_t stride)
{
    if (stride != STRIDE || frame > 1) {
        puts("result=invalid_layout");
        return 0;
    }
    unsigned checked = 0;
    for (int y = 0; y < SIDE; ++y) {
        for (int x = 0; x < SIDE; ++x) {
            // Interior lies above y=32 and below y=224-2*abs(x-128).
            // Leave a one-pixel margin around the three edges.
            int base = 2*y + 1 - 64;
            int slope = 448 - (2*y + 1) - 2*abs(2*x + 1 - 256);
            int outside = base < -2 || slope < -4;
            if (!outside && (base <= 2 || slope <= 4))
                continue;
            const unsigned char *want = expected[frame][outside];
            const unsigned char *p = pixels + y*stride + x*4;
            int wrong = memcmp(p, want, 4);
            ++checked;
            if (wrong || (x == 128 && y == 96) || (x == 8 && y == 8))
                printf("frame=%u xy=%d,%d want=%02x%02x%02x%02x got=%02x%02x%02x%02x\n",
                       frame, x, y, want[0], want[1], want[2], want[3],
                       p[0], p[1], p[2], p[3]);
            if (wrong) {
                puts(frame && !memcmp(p, expected[0][outside], 4)
                     ? "result=stale_pixel" : "result=wrong_pixel");
                return 0;
            }
        }
    }
    printf("frame=%u checked_pixels=%u\n", frame, checked);
    return 1;
}

#define REQUIRE(expr) do { if (!(expr)) { \
    fprintf(stderr, "failed=%s egl=%#x gl=%#x\n", #expr, eglGetError(), glGetError()); \
    return 0; } } while (0)

static int gl_clean(void)
{
    GLenum error = glGetError();
    if (error != GL_NO_ERROR)
        fprintf(stderr, "gl_error=%#x\n", error);
    return error == GL_NO_ERROR;
}

static int attach(GLuint program, GLenum type, const char *source)
{
    GLuint shader = glCreateShader(type);
    glShaderSource(shader, 1, &source, NULL);
    glCompileShader(shader);
    GLint ok = 0;
    glGetShaderiv(shader, GL_COMPILE_STATUS, &ok);
    if (ok)
        glAttachShader(program, shader);
    else {
        char log[1024] = {0};
        glGetShaderInfoLog(shader, sizeof(log), NULL, log);
        fprintf(stderr, "shader=%s\n", log);
    }
    glDeleteShader(shader);
    return ok;
}

static int draw(void)
{
    GLuint fbo, buffer;
    glGenFramebuffers(1, &fbo);
    glBindFramebuffer(GL_FRAMEBUFFER, fbo);
    glGenRenderbuffers(1, &buffer);
    glBindRenderbuffer(GL_RENDERBUFFER, buffer);
    glRenderbufferStorage(GL_RENDERBUFFER, GL_RGBA8, SIDE, SIDE);
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, buffer);
    REQUIRE(glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE);
    glDisable(GL_DITHER);
    glDisable(GL_BLEND);
    glViewport(0, 0, SIDE, SIDE);
    glPixelStorei(GL_PACK_ALIGNMENT, 1);
    GLuint program = glCreateProgram();
    REQUIRE(attach(program, GL_VERTEX_SHADER,
        "#version 300 es\n"
        "const vec2 v[3]=vec2[3](vec2(-.75,-.75),vec2(.75,-.75),vec2(0.,.75));"
        "void main(){gl_Position=vec4(v[gl_VertexID],0.,1.);}"));
    REQUIRE(attach(program, GL_FRAGMENT_SHADER,
        "#version 300 es\nprecision highp float;uniform vec4 color;out vec4 p;"
        "void main(){p=color;}"));
    glLinkProgram(program);
    GLint linked = 0;
    glGetProgramiv(program, GL_LINK_STATUS, &linked);
    REQUIRE(linked);
    glUseProgram(program);
    GLint color = glGetUniformLocation(program, "color");
    REQUIRE(color >= 0);
    for (int i = 0; i < 2; ++i) {
        glClearColor(0, 0, i, 1);
        glClear(GL_COLOR_BUFFER_BIT);
        glUniform4f(color, 1-i, i, 0, 1);
        glDrawArrays(GL_TRIANGLES, 0, 3);
        REQUIRE(gl_clean());
        GLsync fence = glFenceSync(GL_SYNC_GPU_COMMANDS_COMPLETE, 0);
        REQUIRE(fence);
        struct timespec ts;
        REQUIRE(!clock_gettime(CLOCK_MONOTONIC, &ts));
        unsigned long long start = (unsigned long long)ts.tv_sec * 1000000000 + ts.tv_nsec;
        GLenum status = glClientWaitSync(fence, GL_SYNC_FLUSH_COMMANDS_BIT, 2000000000ULL);
        REQUIRE(!clock_gettime(CLOCK_MONOTONIC, &ts));
        unsigned long long elapsed = (unsigned long long)ts.tv_sec * 1000000000 + ts.tv_nsec - start;
        printf("frame=%d gl_wait=%#x wait_ns=%llu\n", i, status, elapsed);
        glDeleteSync(fence);
        REQUIRE(status == GL_ALREADY_SIGNALED || status == GL_CONDITION_SATISFIED);
        memset(pixels, 0xa5, sizeof(pixels));
        glReadPixels(0, 0, SIDE, SIDE, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
        REQUIRE(gl_clean());
        REQUIRE(check_frame(i, STRIDE));
    }
    return 1;
}

static int run(EGLDisplay dpy)
{
    EGLConfig cfg;
    EGLint count;
    const EGLint attrs[] = { EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
                             EGL_SURFACE_TYPE, 0, EGL_NONE };
    const EGLint version[] = { EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE };
    REQUIRE(eglInitialize(dpy, NULL, NULL));
    REQUIRE(eglBindAPI(EGL_OPENGL_ES_API));
    REQUIRE(eglChooseConfig(dpy, attrs, &cfg, 1, &count) && count == 1);
    EGLContext ctx = eglCreateContext(dpy, cfg, EGL_NO_CONTEXT, version);
    REQUIRE(ctx != EGL_NO_CONTEXT);
    REQUIRE(eglMakeCurrent(dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, ctx));
    int allowed = renderer_ok((const char *)glGetString(GL_VENDOR),
                              (const char *)glGetString(GL_RENDERER));
    int ok = allowed && draw();
    eglMakeCurrent(dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
    eglDestroyContext(dpy, ctx);
    return ok;
}

int render_frames(int fd)
{
    struct gbm_device *dev = gbm_create_device(fd);
    if (!dev) {
        perror("gbm_create_device");
        return 1;
    }
    EGLDisplay dpy = eglGetPlatformDisplay(EGL_PLATFORM_GBM_KHR, dev, NULL);
    int ok = dpy != EGL_NO_DISPLAY && run(dpy);
    if (dpy != EGL_NO_DISPLAY)
        eglTerminate(dpy);
    gbm_device_destroy(dev);
    if (ok)
        puts("result=patterns_match requires_external_submit_and_kernel_evidence");
    return !ok;
}
