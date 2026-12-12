#import "@preview/haita:0.4.0": *
#import "./links.typ": links
#import "@preview/cmarker:0.1.10"

// temporary workaround so I don't need to write so many include statements
#let chapter-path(path) = chapter(path, content: include path + ".typ")

#let other(..args) = (kind: "other", ..args.named())

#book(
  title: "Paiagram " + links.paiagram-version + " Documentation",
  description: "Paiagram user documentation",
  base-url: "https://paiagram.com",
  authors: ("Jeremy Gao",),
  lang: "en",
  html-renderer: new-hamber.html-renderer.with(
    sidebar-image: html.div(
      class: "p-6",
      image("../assets/paiagram-adaptive-no-bg.svg"),
    ),
    extra-head-content: {
      // tracking script
      html.elem("script", attrs: (
        defer: "",
        src: "https://stats.paiagram.com/script.js",
        data-website-id: "958a845f-415f-459e-b5a5-7bae194ba9c2",
      ))
      // icon font
      html.link(
        rel: "stylesheet",
        type: "text/css",
        href: "https://cdn.jsdelivr.net/npm/@phosphor-icons/web@2.1.2/src/bold/style.css",
      )
    },
    footer-content: [
      Powered by #link("https://github.com/wensimehrp/haita")[Haita]. Return to #link(
        links.home,
      )[home page]
    ],
  ),
  tree: (
    chapter-path("index"),
    chapter-path("a-guide-to-timetabling"),
    chapter-path("resources"),
    other(content: [= Model], children: (
      chapter-path("model/overview"),
      chapter-path("model/network"),
      chapter-path("model/route"),
      chapter-path("model/trips-vehicles"),
    )),
    other(content: [= User Interface], children: (
      chapter-path("panels/index"),
      chapter-path("panels/diagram"),
      chapter-path("panels/map"),
      chapter-path("panels/route_timetable"),
      chapter-path("panels/station"),
    )),
    other(content: [= Importing], children: (
      chapter-path("import/qetrc"),
      chapter-path("import/oudia"),
      chapter-path("import/gtfs"),
      chapter-path("import/jgrpp-orderlist"),
    )),
    other(content: [= Exporting], children: (
      chapter-path("export/pdf"),
      chapter-path("export/paia"),
      chapter-path("export/oudia"),
      chapter-path("export/typst-diagram"),
    )),
    divider(),
    chapter-path("misc/extensions"),
    chapter-path("misc/web"),
    chapter-path("misc/debugging"),
    chapter("changelog", content: [
      #title[Changelog]
      #cmarker.render(label-prefix: "changelog-", read("../CHANGELOG.md"), h1-level: 0)
    ]),
    chapter("license", content: [
      #title[License] <software-license>

      This is the License of Paiagram #links.paiagram-version.

      #cmarker.render(label-prefix: "license-", read("../LICENSE.md"))
    ]),
    chapter-path("misc/notes"),
  ),
)
