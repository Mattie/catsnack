# Keep inserted values opaque

catsnack emits inserted values once without scanning them for more catsnack syntax; recursive expansion belongs to included sources. We chose predictable data insertion over recursive value templating so a value cannot become a source or change the expansion graph after planning.

<!-- 🐈{#raw} -->
