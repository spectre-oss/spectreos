# Where the rules come from

Research date 2026-12-15. Only public historical design references informed the independent Bhoo specification here; no upstream Microsoft PDFs, figures, videos, fonts, or code are bundled in this repository.

## Historical evidence

- **0** [Microsoft, UI Design and Interaction Guide for Windows Phone 7, July 2010 v2.0](https://tableless.github.io/exemplos/pdf/guidelines-interface-mobiles/UI%20Design%20and%20Interaction%20Guide%20for%20Windows%20Phone%207%20v2.0.pdf), mirrored pre-release guide. Printed pages 30–37 inform the four-command bar and overflow, 40–41 the type family, 46–49 tiles and toast, 52–65 navigation, themes and launch choreography, 72–91 touch spacing and gestures, 138–189 controls, 190–199 writing. The guide mixes physical and pixel units. Bhoo sizes below are independent.
- **139** [Shum and Smuga, Designing Windows Phone 7 Series](https://davidvkimball.com/posts/everything-we-know-about-microsofts-metro-design-language/designing-windows-phone-7-series-mix10.pdf), principle slides. Use typography, movement and the content itself to signal what matters. **37** [Phone brand manual](https://alfredotroche.com/assets/wp7_brand-identity-guidelines.pdf) concerns brand communications. Exclude its marks and marketing layouts from controls.
- **19** [Windows Phone Developer Blog on alignment](https://blogs.windows.com/windowsdeveloper/2011/02/25/10-of-10-aesthetics-and-alignment-matter/) informs the common leading edge for headings and content.
- **31** [Windows Phone Developer Blog on pivots and panoramas](https://blogs.windows.com/windowsdeveloper/2011/01/31/8-of-10-understanding-pivots-and-panoramic-view-controls/) and 0 pp. 164–175 inform the distinction between exploring a hub and switching views.
- **85** [Windows 8 User experience guidelines](https://aresluna.org/ui-style-guides/Windows/Windows%208%20User%20experience%20guidelines%20(2012).pdf), p. 95 onward, supplies the two-level collection model. **86** [Windows 8.1 Design and coding guidelines](https://tilsgee.github.io/DesignGuidelinesArchive/uwp8.1.pdf), sections on secondary tiles, tiles and badges, and toast, informs shell behavior. Both are archived copies.

## Later comparisons

- **15** [Segoe UI family](https://learn.microsoft.com/en-us/typography/font-list/segoe-ui) informs the installed desktop fallback. **38** [Community theme swatches](https://superdevresources.com/directory/design-resources/windows-phone-theme-colors/) gives historical cyan #1BA1E2. The default palette adjusts the blue for legibility.
- **110** [Badge notifications](https://learn.microsoft.com/en-us/windows/apps/design/shell/tiles-and-notifications/badges) informs count overflow. **123** [Timing and easing](https://learn.microsoft.com/en-us/windows/apps/design/motion/timing-and-easing) informs the distinction between entering and leaving. These later conventions do not date the original Phone controls.

## Editorial decisions

Use Phone for compact composition and Windows 8 for grouped wide views. Where they differ, the explicit Bhoo contract wins. All token values, keyboard behavior, breakpoints, reduced motion, accessibility targets, desktop extensions and mappings are local proposals. Bhoo family names come from the [library inventory](../components.md). Record the source ID, section, affected rule and reason here when changing historical interpretations.
