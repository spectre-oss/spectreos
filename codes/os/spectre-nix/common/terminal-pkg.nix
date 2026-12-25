{ pkgs }:

# Scope touch arbitration to Console. Other VTE users keep their native
# selection and mouse reporting behavior.
pkgs.gnome-console.override {
  vte-gtk4 = pkgs.vte-gtk4.overrideAttrs (old: {
    patches = (old.patches or [ ]) ++ [ ./vte-touch-scroll.patch ];
  });
}
