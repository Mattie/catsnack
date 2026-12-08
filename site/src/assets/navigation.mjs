const navigation = document.querySelector(".mobile-nav");
const narrow = window.matchMedia("(max-width: 820px)");
// Keep the page first on small screens; the native disclosure stays keyboard usable.
navigation.open = !narrow.matches;
narrow.addEventListener("change", event => { navigation.open = !event.matches; });
