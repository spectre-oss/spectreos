// SPDX-License-Identifier: GPL-3.0-only
// Host renderer. Manrope Bold from the installer, SIL OFL 1.1.
#include <cairo-ft.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

enum { W = 1080, H = 2340 };
static cairo_t *cr;
static void color(unsigned rgb) {
    cairo_set_source_rgb(cr, (rgb >> 16) / 255., (rgb >> 8 & 255) / 255., (rgb & 255) / 255.);
}
static void box(int x, int y, int w, int h, unsigned rgb) {
    color(rgb);
    cairo_rectangle(cr, x, y, w, h);
    cairo_fill(cr);
}
static void label(int x, int y, int size, unsigned rgb, const char *s) {
    color(rgb);
    cairo_set_font_size(cr, size);
    cairo_move_to(cr, x, y);
    cairo_show_text(cr, s);
}
int main(int argc, char **argv) {
    if (argc != 3 || (argv[2][0] != 'A' && argv[2][0] != 'B')) return 1;
    int second = argv[2][0] == 'B';
    FT_Library lib;
    FT_Face ft;
    if (FT_Init_FreeType(&lib) || FT_New_Face(lib, argv[1], 0, &ft)) return 1;
    cairo_font_face_t *face = cairo_ft_font_face_create_for_ft_face(ft, 0);
    cairo_surface_t *img = cairo_image_surface_create(CAIRO_FORMAT_RGB24, W, H);
    cr = cairo_create(img);
    cairo_set_font_face(cr, face);
    unsigned ink = 0xf3f6fa, muted = 0xa2b1c6, accent = second ? 0xffaa52 : 0x5de9c7;
    box(0,0,W,H,0x0b1019);
    for (int i=0;i<3;i++) box(80+17*i,142-10*i,11,26+10*i,accent);
    label(152,168,43,ink,"SpectreOS Lab");
    label(842,166,35,accent,"FAJITA");
    box(80,224,920,2,0x364355);
#ifdef INPUT_LAB
    label(76,385,94,ink,"Input test");
    label(80,465,41,muted,"Draw here. Tap to change the color.");
    box(80,540,920,920,0x151f2f);
    for (int x=120;x<=960;x+=60)
        for (int y=580;y<=1420;y+=60) {
            color(0x41516b);
            cairo_arc(cr,x,y,3,0,2*M_PI);
            cairo_fill(cr);
        }
    color(accent);
    cairo_set_line_width(cr,7);
    cairo_arc(cr,540,1000,124,0,2*M_PI);
    cairo_stroke(cr);
    label(485,1054,148,accent,argv[2]);
    for (int i=0;i<4;i++) {
        const char *names[]={"Volume up","Volume down","Power","Alert slider"};
        int x=80+(i%2)*470, y=1550+(i/2)*164;
        box(x,y,450,143,0x1b2535);
        label(x+89,y+88,42,ink,names[i]);
        color(0x536076);
        cairo_arc(cr,x+47,y+72,16,0,2*M_PI);
        cairo_fill(cr);
    }
    label(80,1930,33,muted,"Slider");
    label(248,1930,33,ink,"Silent");
    label(461,1930,33,ink,"Vibrate");
    label(690,1930,33,ink,"Ring");
    label(80,2000,33,muted,"Cover");
    label(248,2000,33,ink,"Open");
    label(461,2000,33,ink,"Closed");
    label(80,2115,40,ink,"Auto return to Fastboot");
    box(80,2180,920,12,0x364355);
#else
#ifdef PRIME_LAB
    label(76,385,94,ink,"Buffer test");
    label(80,468,40,muted,"CPU pixels   /   MSM PRIME   /   KMS");
#elif defined(POWER_LAB)
    label(76,385,94,ink,second?"Display awake":"Display test");
    label(80,468,41,muted,second?"Panel enabled again":"Screen will turn off for four seconds");
#else
    label(76,385,94,ink,"Display test");
    label(80,468,42,muted,"OnePlus 6T   /   1080 × 2340   /   60 Hz");
#endif
    for (int i=0; i<60; i++) {
        double a = i * M_PI / 30;
        int r = i % 5 ? 382 : 358;
        color(i % 5 ? 0x536076 : ink);
        cairo_set_line_width(cr, i % 5 ? 3 : 6);
        cairo_move_to(cr,540+r*cos(a),1030+r*sin(a));
        cairo_line_to(cr,540+400*cos(a),1030+400*sin(a));
        cairo_stroke(cr);
    }
    color(accent);
    cairo_set_line_width(cr, 24);
    cairo_arc(cr,540,1030,310,0,2*M_PI);
    cairo_stroke(cr);
    label(441,952,51,muted,"FRAME");
    cairo_set_font_size(cr, 284);
    cairo_text_extents_t ext;
    cairo_text_extents(cr,argv[2],&ext);
    label(540-ext.width/2-ext.x_bearing,1204,284,accent,argv[2]);
    unsigned bars[]={0xffffff,0xffff00,0x00ffff,0x00ff00,0xff00ff,0xff0000,0x0000ff};
    for (int i=0;i<7;i++) box(78+i*132,1580,132,205,bars[second?6-i:i]);
    for (int i=0;i<14;i++) box(78+i*66,1801,66,100,i*0x131313);
    label(80,2040,47,ink,"Temporary RAM session");
    label(80,2115,40,muted,"Returns to Fastboot automatically");
    box(80,2190,920,5,accent);
#endif
    if (cairo_status(cr) || cairo_surface_status(img)) return 1;
    cairo_surface_flush(img);
    if (fwrite(cairo_image_surface_get_data(img),4,W*H,stdout)!=W*H) return 1;
    cairo_destroy(cr);
    cairo_surface_t *small=cairo_image_surface_create(CAIRO_FORMAT_RGB24,360,780);
    cr=cairo_create(small);
    cairo_scale(cr,1./3,1./3);
    cairo_set_source_surface(cr,img,0,0);
    cairo_pattern_set_filter(cairo_get_source(cr),CAIRO_FILTER_BEST);
    cairo_paint(cr);
    int rc=cairo_surface_write_to_png(small,second?"B.png":"A.png");
    cairo_destroy(cr);
    cairo_surface_destroy(small);
    cairo_surface_destroy(img);
    cairo_font_face_destroy(face);
    FT_Done_Face(ft);
    FT_Done_FreeType(lib);
    return rc;
}
