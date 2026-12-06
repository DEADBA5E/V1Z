// Managed by GoX v0.4.0

//line remote.gox:1
package main

import (
	"context"
	"strconv"
	"sync/atomic"
	"time"

	"github.com/doors-dev/doors"
	"github.com/doors-dev/gox"
)

type remotePage struct {
	dev doors.Source[bool]
	r *Remote
}

type nowPlaying struct {
	Artist string
	Recording bool
	Title string
}

type presetView struct {
	Candidates int
	Favorite bool
	Preset string
	Total int
}

//line remote.gox:31
func (p *remotePage) Main() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
		__e = __c.Raw("<!doctype html>"); if __e != nil { return }
		__e = __c.Init("html"); if __e != nil { return }
		{
//line remote.gox:33
			__e = __c.Set("lang", "en"); if __e != nil { return }
			__e = __c.Submit(); if __e != nil { return }
			__e = __c.Init("head"); if __e != nil { return }
			{
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.InitVoid("meta"); if __e != nil { return }
				{
//line remote.gox:35
					__e = __c.Set("charset", "utf-8"); if __e != nil { return }
				}
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.InitVoid("meta"); if __e != nil { return }
				{
//line remote.gox:36
					__e = __c.Set("name", "viewport"); if __e != nil { return }
//line remote.gox:36
					__e = __c.Set("content", "width=device-width, initial-scale=1, viewport-fit=cover"); if __e != nil { return }
				}
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.InitVoid("meta"); if __e != nil { return }
				{
//line remote.gox:37
					__e = __c.Set("name", "theme-color"); if __e != nil { return }
//line remote.gox:37
					__e = __c.Set("content", "#0b0b0e"); if __e != nil { return }
				}
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.InitVoid("meta"); if __e != nil { return }
				{
//line remote.gox:38
					__e = __c.Set("name", "apple-mobile-web-app-capable"); if __e != nil { return }
//line remote.gox:38
					__e = __c.Set("content", "yes"); if __e != nil { return }
				}
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Init("title"); if __e != nil { return }
				{
					__e = __c.Submit(); if __e != nil { return }
					__e = __c.Text("V1Z Remote"); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
				__e = __c.Init("style"); if __e != nil { return }
				{
					__e = __c.Submit(); if __e != nil { return }
					__e = __c.Raw(":root {\n\t\t\t\t\tcolor-scheme: dark;\n\t\t\t\t\t--bg: #0b0b0e;\n\t\t\t\t\t--panel: #16161b;\n\t\t\t\t\t--line: #26262e;\n\t\t\t\t\t--text: #f2f2f5;\n\t\t\t\t\t--dim: #8b8b96;\n\t\t\t\t\t--accent: #7c6cff;\n\t\t\t\t\t--danger: #ff4d5e;\n\t\t\t\t}\n\t\t\t\t* {\n\t\t\t\t\tbox-sizing: border-box;\n\t\t\t\t\t-webkit-tap-highlight-color: transparent;\n\t\t\t\t}\n\t\t\t\tbody {\n\t\t\t\t\tmargin: 0;\n\t\t\t\t\tbackground: var(--bg);\n\t\t\t\t\tcolor: var(--text);\n\t\t\t\t\tfont: 16px / 1.35 -apple-system , blinkmacsystemfont , \"Segoe UI\" , roboto ,\n\t\t\t\t\t\tsans-serif;\n\t\t\t\t\tpadding: max(12px, env(safe-area-inset-top)) 16px\n\t\t\t\t\t\tmax(24px, env(safe-area-inset-bottom));\n\t\t\t\t}\n\t\t\t\tmain {\n\t\t\t\t\tmax-width: 560px;\n\t\t\t\t\tmargin: 0 auto;\n\t\t\t\t\tdisplay: grid;\n\t\t\t\t\tgap: 12px;\n\t\t\t\t}\n\t\t\t\tsection {\n\t\t\t\t\tbackground: var(--panel);\n\t\t\t\t\tborder: 1px solid var(--line);\n\t\t\t\t\tborder-radius: 16px;\n\t\t\t\t\tpadding: 14px;\n\t\t\t\t\tdisplay: grid;\n\t\t\t\t\tgap: 12px;\n\t\t\t\t}\n\t\t\t\th2 {\n\t\t\t\t\tmargin: 0;\n\t\t\t\t\tfont-size: 13px;\n\t\t\t\t\tfont-weight: 600;\n\t\t\t\t\tletter-spacing: .08em;\n\t\t\t\t\ttext-transform: uppercase;\n\t\t\t\t\tcolor: var(--dim);\n\t\t\t\t}\n\t\t\t\t.track {\n\t\t\t\t\tdisplay: grid;\n\t\t\t\t\tgrid-template-columns: 72px 1fr;\n\t\t\t\t\tgap: 12px;\n\t\t\t\t\talign-items: center;\n\t\t\t\t}\n\t\t\t\t.track img {\n\t\t\t\t\twidth: 72px;\n\t\t\t\t\theight: 72px;\n\t\t\t\t\tborder-radius: 10px;\n\t\t\t\t\tobject-fit: cover;\n\t\t\t\t\tbackground: var(--line);\n\t\t\t\t}\n\t\t\t\t.title {\n\t\t\t\t\tfont-weight: 700;\n\t\t\t\t\tfont-size: 18px;\n\t\t\t\t\toverflow-wrap: anywhere;\n\t\t\t\t}\n\t\t\t\t.dim {\n\t\t\t\t\tcolor: var(--dim);\n\t\t\t\t\tfont-size: 14px;\n\t\t\t\t}\n\t\t\t\t.rec {\n\t\t\t\t\tcolor: var(--danger);\n\t\t\t\t\tfont-weight: 700;\n\t\t\t\t\tfont-size: 13px;\n\t\t\t\t}\n\t\t\t\t.preset {\n\t\t\t\t\tfont-weight: 600;\n\t\t\t\t\toverflow-wrap: anywhere;\n\t\t\t\t}\n\t\t\t\t.row {\n\t\t\t\t\tdisplay: grid;\n\t\t\t\t\tgrid-auto-flow: column;\n\t\t\t\t\tgrid-auto-columns: 1fr;\n\t\t\t\t\tgap: 8px;\n\t\t\t\t}\n\t\t\t\t.grid {\n\t\t\t\t\tdisplay: grid;\n\t\t\t\t\tgrid-template-columns: repeat(3, 1fr);\n\t\t\t\t\tgap: 8px;\n\t\t\t\t}\n\t\t\t\tbutton,\n\t\t\t\tselect {\n\t\t\t\t\tappearance: none;\n\t\t\t\t\tfont: inherit;\n\t\t\t\t\tcolor: var(--text);\n\t\t\t\t\tbackground: #202027;\n\t\t\t\t\tborder: 1px solid var(--line);\n\t\t\t\t\tborder-radius: 12px;\n\t\t\t\t\tmin-height: 48px;\n\t\t\t\t\tpadding: 8px 10px;\n\t\t\t\t}\n\t\t\t\tbutton:active {\n\t\t\t\t\ttransform: scale(.97);\n\t\t\t\t}\n\t\t\t\tbutton.on {\n\t\t\t\t\tbackground: var(--accent);\n\t\t\t\t\tborder-color: var(--accent);\n\t\t\t\t}\n\t\t\t\tbutton.big {\n\t\t\t\t\tmin-height: 60px;\n\t\t\t\t\tfont-size: 20px;\n\t\t\t\t}\n\t\t\t\tbutton.blackout.on {\n\t\t\t\t\tbackground: var(--danger);\n\t\t\t\t\tborder-color: var(--danger);\n\t\t\t\t}\n\t\t\t\tselect {\n\t\t\t\t\twidth: 100%;\n\t\t\t\t}\n\t\t\t\t.slider {\n\t\t\t\t\tdisplay: grid;\n\t\t\t\t\tgap: 4px;\n\t\t\t\t}\n\t\t\t\t.slider .label {\n\t\t\t\t\tdisplay: flex;\n\t\t\t\t\tjustify-content: space-between;\n\t\t\t\t\tfont-size: 14px;\n\t\t\t\t}\n\t\t\t\tinput[type=\"range\"] {\n\t\t\t\t\twidth: 100%;\n\t\t\t\t\theight: 32px;\n\t\t\t\t\taccent-color: var(--accent);\n\t\t\t\t}\n\t\t\t\t.segments {\n\t\t\t\t\tdisplay: flex;\n\t\t\t\t\tflex-wrap: wrap;\n\t\t\t\t\tgap: 6px;\n\t\t\t\t}\n\t\t\t\t.segments button {\n\t\t\t\t\tflex: 1 0 auto;\n\t\t\t\t\tmin-height: 40px;\n\t\t\t\t\tfont-size: 14px;\n\t\t\t\t}\n\t\t\t\t.segments button:disabled {\n\t\t\t\t\topacity: .4;\n\t\t\t\t}\n\t\t\t\t.error {\n\t\t\t\t\tcolor: var(--danger);\n\t\t\t\t\tfont-size: 14px;\n\t\t\t\t\toverflow-wrap: anywhere;\n\t\t\t\t}\n\t\t\t\tbutton.dev {\n\t\t\t\t\tmin-height: 40px;\n\t\t\t\t\tfont-size: 14px;\n\t\t\t\t\tcolor: var(--dim);\n\t\t\t\t\tbackground: none;\n\t\t\t\t}"); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
			__e = __c.Init("body"); if __e != nil { return }
			{
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Init("main"); if __e != nil { return }
				{
					__e = __c.Submit(); if __e != nil { return }
//line remote.gox:199
					__e = __c.Any(p.nowPlaying()); if __e != nil { return }
//line remote.gox:200
					__e = __c.Any(p.preset()); if __e != nil { return }
//line remote.gox:201
					__e = __c.Any(p.show()); if __e != nil { return }
//line remote.gox:202
					__e = __c.Any(p.look()); if __e != nil { return }
//line remote.gox:203
					__e = __c.Any(p.artwork()); if __e != nil { return }
//line remote.gox:204
					__e = __c.Any(p.developer()); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
		}
		__e = __c.Close(); if __e != nil { return }
	return })
//line remote.gox:208
}

//line remote.gox:210
func (p *remotePage) nowPlaying() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
//line remote.gox:212
		track := doors.DeriveBeam(p.r.state, func(s RemoteState) nowPlaying {
		return nowPlaying{Artist: s.Artist, Recording: s.Recording, Title: s.Title}
	})

		__e = __c.Init("section"); if __e != nil { return }
		{
			__e = __c.Submit(); if __e != nil { return }
//line remote.gox:217
			__e = __c.Any(track.Bind(func(t nowPlaying) gox.Elem {
			return gox.Elem(func(__c gox.Cursor) (__e error) {
				ctx := __c.Context(); _ = ctx
				__e = __c.Init("div"); if __e != nil { return }
				{
//line remote.gox:218
					__e = __c.Set("class", "track"); if __e != nil { return }
					__e = __c.Submit(); if __e != nil { return }
					__e = __c.InitVoid("img"); if __e != nil { return }
					{
//line remote.gox:219
						__e = __c.Set("src", artworkURL(t.Title, t.Artist)); if __e != nil { return }
//line remote.gox:219
						__e = __c.Set("alt", ""); if __e != nil { return }
					}
					__e = __c.Submit(); if __e != nil { return }
					__e = __c.Init("div"); if __e != nil { return }
					{
						__e = __c.Submit(); if __e != nil { return }
						__e = __c.Init("div"); if __e != nil { return }
						{
//line remote.gox:221
							__e = __c.Set("class", "title"); if __e != nil { return }
							__e = __c.Submit(); if __e != nil { return }
//line remote.gox:222
							if t.Title == "" {
								__e = __c.Text("Nothing playing"); if __e != nil { return }
							} else  {
//line remote.gox:225
								__e = __c.Any(t.Title); if __e != nil { return }
							}
						}
						__e = __c.Close(); if __e != nil { return }
						__e = __c.Init("div"); if __e != nil { return }
						{
//line remote.gox:228
							__e = __c.Set("class", "dim"); if __e != nil { return }
							__e = __c.Submit(); if __e != nil { return }
//line remote.gox:228
							__e = __c.Any(t.Artist); if __e != nil { return }
						}
						__e = __c.Close(); if __e != nil { return }
//line remote.gox:229
						if t.Recording {
							__e = __c.Init("div"); if __e != nil { return }
							{
//line remote.gox:230
								__e = __c.Set("class", "rec"); if __e != nil { return }
								__e = __c.Submit(); if __e != nil { return }
								__e = __c.Text("● REC"); if __e != nil { return }
							}
							__e = __c.Close(); if __e != nil { return }
						}
					}
					__e = __c.Close(); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
			return })
//line remote.gox:234
		})); if __e != nil { return }
		}
		__e = __c.Close(); if __e != nil { return }
	return })
//line remote.gox:236
}

//line remote.gox:238
func (p *remotePage) preset() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
//line remote.gox:240
		view := doors.DeriveBeam(p.r.state, func(s RemoteState) presetView {
		return presetView{Candidates: s.Candidates, Favorite: s.Favorite, Preset: s.Preset, Total: s.Total}
	})

		__e = __c.Init("section"); if __e != nil { return }
		{
			__e = __c.Submit(); if __e != nil { return }
			__e = __c.Init("h2"); if __e != nil { return }
			{
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Text("Preset"); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
//line remote.gox:246
			__e = __c.Any(view.Bind(func(v presetView) gox.Elem {
			return gox.Elem(func(__c gox.Cursor) (__e error) {
				ctx := __c.Context(); _ = ctx
				__e = __c.Init("div"); if __e != nil { return }
				{
//line remote.gox:247
					__e = __c.Set("class", "preset"); if __e != nil { return }
					__e = __c.Submit(); if __e != nil { return }
//line remote.gox:247
					__e = __c.Any(presetName(v.Preset)); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
				__e = __c.Init("div"); if __e != nil { return }
				{
//line remote.gox:248
					__e = __c.Set("class", "dim"); if __e != nil { return }
					__e = __c.Submit(); if __e != nil { return }
//line remote.gox:248
					__e = __c.Any(v.Preset); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
				__e = __c.Init("div"); if __e != nil { return }
				{
//line remote.gox:249
					__e = __c.Set("class", "dim"); if __e != nil { return }
					__e = __c.Submit(); if __e != nil { return }
//line remote.gox:249
					__e = __c.Any(v.Candidates); if __e != nil { return }
					__e = __c.Text(" of "); if __e != nil { return }
//line remote.gox:249
					__e = __c.Any(v.Total); if __e != nil { return }
					__e = __c.Text(" in rotation"); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
				__e = __c.Init("div"); if __e != nil { return }
				{
//line remote.gox:250
					__e = __c.Set("class", "row"); if __e != nil { return }
					__e = __c.Submit(); if __e != nil { return }
					__e = __c.Init("button"); if __e != nil { return }
					{
//line remote.gox:252
						__e = __c.Set("class", "big"); if __e != nil { return }
//line remote.gox:253
						__e = __c.Modify(p.click(func() {
						p.r.api.show.Prev()
					})); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
						__e = __c.Text("‹"); if __e != nil { return }
					}
					__e = __c.Close(); if __e != nil { return }
					__e = __c.Init("button"); if __e != nil { return }
					{
//line remote.gox:259
						__e = __c.Set("class", "big"); if __e != nil { return }
//line remote.gox:260
						__e = __c.Modify(p.click(func() {
						p.r.api.show.Random()
					})); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
						__e = __c.Text("⤮"); if __e != nil { return }
					}
					__e = __c.Close(); if __e != nil { return }
					__e = __c.Init("button"); if __e != nil { return }
					{
//line remote.gox:266
						__e = __c.Set("class", "big"); if __e != nil { return }
//line remote.gox:267
						__e = __c.Modify(p.click(func() {
						p.r.api.show.Next()
					})); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
						__e = __c.Text("›"); if __e != nil { return }
					}
					__e = __c.Close(); if __e != nil { return }
					__e = __c.Init("button"); if __e != nil { return }
					{
//line remote.gox:273
						__e = __c.Set("class", func() any {
						if v.Favorite {
							return "big on"
						}
						return "big"
					}()); if __e != nil { return }
//line remote.gox:279
						__e = __c.Modify(p.click(func() {
						p.r.api.show.SetFavorite(v.Preset, !v.Favorite)
					})); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
						__e = __c.Text("★"); if __e != nil { return }
					}
					__e = __c.Close(); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
			return })
//line remote.gox:285
		})); if __e != nil { return }
//line remote.gox:286
			__e = __c.Any(p.scope()); if __e != nil { return }
		}
		__e = __c.Close(); if __e != nil { return }
	return })
//line remote.gox:288
}

//line remote.gox:290
func (p *remotePage) scope() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
//line remote.gox:292
		scope := doors.DeriveBeam(p.r.state, func(s RemoteState) string {
		return s.Settings.Scope
	})
	families := p.r.state.Get().Families

//line remote.gox:297
		__e = __c.Any(scope.Bind(func(current string) gox.Elem {
		return gox.Elem(func(__c gox.Cursor) (__e error) {
			ctx := __c.Context(); _ = ctx
			__e = __c.Init("select"); if __e != nil { return }
			{
//line remote.gox:299
				__e = __c.Modify(doors.AChange{
				On: func(ctx context.Context, r doors.RequestEvent[doors.ChangeEvent]) bool {
					p.r.patch(ctx, map[string]any{"scope": r.Event().Value})
					return false
				},
			}); if __e != nil { return }
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Init("option"); if __e != nil { return }
				{
//line remote.gox:305
					__e = __c.Set("value", ""); if __e != nil { return }
//line remote.gox:305
					__e = __c.Set("selected", current == ""); if __e != nil { return }
					__e = __c.Submit(); if __e != nil { return }
					__e = __c.Text("All families"); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
				__e = __c.Init("option"); if __e != nil { return }
				{
//line remote.gox:306
					__e = __c.Set("value", favoritesScope); if __e != nil { return }
//line remote.gox:306
					__e = __c.Set("selected", current == favoritesScope); if __e != nil { return }
					__e = __c.Submit(); if __e != nil { return }
					__e = __c.Text("★ Favorites"); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
//line remote.gox:307
				for _, f := range families {
					__e = __c.Init("option"); if __e != nil { return }
					{
//line remote.gox:308
						__e = __c.Set("value", f); if __e != nil { return }
//line remote.gox:308
						__e = __c.Set("selected", current == f); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
//line remote.gox:308
						__e = __c.Any(f); if __e != nil { return }
					}
					__e = __c.Close(); if __e != nil { return }
				}
			}
			__e = __c.Close(); if __e != nil { return }
		return })
//line remote.gox:311
	})); if __e != nil { return }
	return })
//line remote.gox:312
}

//line remote.gox:314
func (p *remotePage) show() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
		__e = __c.Init("section"); if __e != nil { return }
		{
			__e = __c.Submit(); if __e != nil { return }
			__e = __c.Init("h2"); if __e != nil { return }
			{
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Text("Show"); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
			__e = __c.Init("div"); if __e != nil { return }
			{
//line remote.gox:317
				__e = __c.Set("class", "grid"); if __e != nil { return }
				__e = __c.Submit(); if __e != nil { return }
//line remote.gox:318
				__e = __c.Any(p.toggle("Auto", "auto", "", func(s Settings) bool {
				return s.Auto
			})); if __e != nil { return }
//line remote.gox:321
				__e = __c.Any(p.toggle("Shuffle", "shuffle", "", func(s Settings) bool {
				return s.Shuffle
			})); if __e != nil { return }
//line remote.gox:324
				__e = __c.Any(p.toggle("Beat sync", "beatSync", "", func(s Settings) bool {
				return s.BeatSync
			})); if __e != nil { return }
//line remote.gox:327
				__e = __c.Any(p.toggle("HUD", "hud", "", func(s Settings) bool {
				return s.HUD
			})); if __e != nil { return }
//line remote.gox:330
				__e = __c.Any(p.toggle("QR code", "qr", "", func(s Settings) bool {
				return s.QR
			})); if __e != nil { return }
//line remote.gox:333
				__e = __c.Any(p.toggle("Blackout", "blackout", "blackout", func(s Settings) bool {
				return s.Blackout
			})); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
//line remote.gox:337
			__e = __c.Any(&slider{
			format: seconds,
			get: func(s Settings) float64 {
				return s.Interval
			},
			key: "interval",
			label: "Change every",
			max: 60,
			min: 2,
			r: p.r,
			step: 1,
		}); if __e != nil { return }
//line remote.gox:349
			__e = __c.Any(&slider{
			format: seconds,
			get: func(s Settings) float64 {
				return s.Transition
			},
			key: "transition",
			label: "Transition",
			max: 10,
			min: 0,
			r: p.r,
			step: 0.1,
		}); if __e != nil { return }
		}
		__e = __c.Close(); if __e != nil { return }
	return })
//line remote.gox:362
}

//line remote.gox:364
func (p *remotePage) look() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
		__e = __c.Init("section"); if __e != nil { return }
		{
			__e = __c.Submit(); if __e != nil { return }
			__e = __c.Init("h2"); if __e != nil { return }
			{
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Text("Colour grade"); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
//line remote.gox:367
			__e = __c.Any(&slider{
			format: percent,
			get: func(s Settings) float64 {
				return s.Grade
			},
			key: "grade",
			label: "Strength",
			max: 1,
			min: 0,
			r: p.r,
			step: 0.01,
		}); if __e != nil { return }
//line remote.gox:379
			__e = __c.Any(p.segments("gradeMode", []string{"luma", "hue"}, func(s Settings) string {
			return s.GradeMode
		})); if __e != nil { return }
		}
		__e = __c.Close(); if __e != nil { return }
	return })
//line remote.gox:383
}

//line remote.gox:385
func (p *remotePage) artwork() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
		__e = __c.Init("section"); if __e != nil { return }
		{
			__e = __c.Submit(); if __e != nil { return }
			__e = __c.Init("h2"); if __e != nil { return }
			{
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Text("Artwork layer"); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
//line remote.gox:388
			__e = __c.Any(&slider{
			format: percent,
			get: func(s Settings) float64 {
				return s.ArtOpacity
			},
			key: "artOpacity",
			label: "Opacity",
			max: 1,
			min: 0,
			r: p.r,
			step: 0.01,
		}); if __e != nil { return }
//line remote.gox:400
			__e = __c.Any(&slider{
			format: percent,
			get: func(s Settings) float64 {
				return s.ArtScale
			},
			key: "artScale",
			label: "Size",
			max: 1,
			min: 0,
			r: p.r,
			step: 0.01,
		}); if __e != nil { return }
//line remote.gox:412
			__e = __c.Any(&slider{
			format: percent,
			get: func(s Settings) float64 {
				return s.ArtWarp
			},
			key: "artWarp",
			label: "Warp",
			max: 1,
			min: 0,
			r: p.r,
			step: 0.01,
		}); if __e != nil { return }
//line remote.gox:424
			__e = __c.Any(&slider{
			format: percent,
			get: func(s Settings) float64 {
				return s.ArtKey
			},
			key: "artKey",
			label: "Black key",
			max: 1,
			min: 0,
			r: p.r,
			step: 0.01,
		}); if __e != nil { return }
//line remote.gox:436
			__e = __c.Any(&slider{
			format: percent,
			get: func(s Settings) float64 {
				return s.ArtScreen
			},
			key: "artScreen",
			label: "Screen blend",
			max: 1,
			min: 0,
			r: p.r,
			step: 0.01,
		}); if __e != nil { return }
//line remote.gox:448
			__e = __c.Any(p.segments("artEffect", artEffects, func(s Settings) string {
			return s.ArtEffect
		})); if __e != nil { return }
		}
		__e = __c.Close(); if __e != nil { return }
	return })
//line remote.gox:452
}

//line remote.gox:454
func (p *remotePage) developer() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
//line remote.gox:455
		__e = __c.Any(p.dev.Bind(func(on bool) gox.Elem {
		return gox.Elem(func(__c gox.Cursor) (__e error) {
			ctx := __c.Context(); _ = ctx
//line remote.gox:456
			if on {
//line remote.gox:457
				__e = __c.Any(p.engines()); if __e != nil { return }
			}
			__e = __c.Init("button"); if __e != nil { return }
			{
//line remote.gox:460
				__e = __c.Set("class", "dev" + map[bool]string{false: "", true: " on"}[on]); if __e != nil { return }
//line remote.gox:461
				__e = __c.Modify(doors.AClick{
				On: func(ctx context.Context, _ doors.RequestPointer) bool {
					p.dev.Update(ctx, !p.dev.Get())
					return false
				},
			}); if __e != nil { return }
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Text("Developer mode"); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
		return })
//line remote.gox:469
	})); if __e != nil { return }
	return })
//line remote.gox:470
}

//line remote.gox:472
func (p *remotePage) engines() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
//line remote.gox:474
		status := doors.DeriveBeam(p.r.state, func(s RemoteState) RemoteEngine {
		return s.Engine
	})
	specs := p.r.api.engines()

		__e = __c.Init("section"); if __e != nil { return }
		{
			__e = __c.Submit(); if __e != nil { return }
			__e = __c.Init("h2"); if __e != nil { return }
			{
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Text("Render engine"); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
//line remote.gox:481
			__e = __c.Any(status.Bind(func(e RemoteEngine) gox.Elem {
			return gox.Elem(func(__c gox.Cursor) (__e error) {
				ctx := __c.Context(); _ = ctx
//line remote.gox:482
				if len(specs) == 0 {
					__e = __c.Init("div"); if __e != nil { return }
					{
//line remote.gox:483
						__e = __c.Set("class", "dim"); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
						__e = __c.Text("Start v1z with -engine-workers to switch engines."); if __e != nil { return }
					}
					__e = __c.Close(); if __e != nil { return }
				} else  {
					__e = __c.Init("div"); if __e != nil { return }
					{
//line remote.gox:485
						__e = __c.Set("class", "segments"); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
//line remote.gox:486
						for _, spec := range specs {
							__e = __c.Init("button"); if __e != nil { return }
							{
//line remote.gox:488
								__e = __c.Set("class", map[bool]string{false: "", true: "on"}[spec.ID == e.Selected]); if __e != nil { return }
//line remote.gox:489
								__e = __c.Set("disabled", spec.Unavailable != ""); if __e != nil { return }
//line remote.gox:490
								__e = __c.Set("title", spec.Unavailable); if __e != nil { return }
//line remote.gox:491
								__e = __c.Modify(doors.AClick{
								On: func(ctx context.Context, _ doors.RequestPointer) bool {
									p.r.selectEngine(ctx, spec.ID)
									return false
								},
							}); if __e != nil { return }
								__e = __c.Submit(); if __e != nil { return }
//line remote.gox:497
								__e = __c.Any(spec.Name); if __e != nil { return }
							}
							__e = __c.Close(); if __e != nil { return }
						}
					}
					__e = __c.Close(); if __e != nil { return }
					__e = __c.Init("div"); if __e != nil { return }
					{
//line remote.gox:501
						__e = __c.Set("class", "dim"); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
//line remote.gox:502
						if e.Pending {
							__e = __c.Text("Starting "); if __e != nil { return }
//line remote.gox:503
							__e = __c.Any(e.Selected); if __e != nil { return }
							__e = __c.Text("…"); if __e != nil { return }
						} else  {
							__e = __c.Text("Showing "); if __e != nil { return }
//line remote.gox:505
							__e = __c.Any(e.Active); if __e != nil { return }
						}
					}
					__e = __c.Close(); if __e != nil { return }
//line remote.gox:508
					if e.LastError != "" {
						__e = __c.Init("div"); if __e != nil { return }
						{
//line remote.gox:509
							__e = __c.Set("class", "error"); if __e != nil { return }
							__e = __c.Submit(); if __e != nil { return }
//line remote.gox:509
							__e = __c.Any(e.LastError); if __e != nil { return }
						}
						__e = __c.Close(); if __e != nil { return }
					}
				}
			return })
//line remote.gox:512
		})); if __e != nil { return }
		}
		__e = __c.Close(); if __e != nil { return }
	return })
//line remote.gox:514
}

func (p *remotePage) click(action func()) doors.AClick {
	return doors.AClick{
		On: func(ctx context.Context, _ doors.RequestPointer) bool {
			action()
			p.r.refresh(ctx)
			return false
		},
	}
}

//line remote.gox:526
func (p *remotePage) toggle(label, key, class string, get func(Settings) bool) gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
//line remote.gox:528
		on := doors.DeriveBeam(p.r.state, func(s RemoteState) bool {
		return get(s.Settings)
	})

//line remote.gox:532
		__e = __c.Any(on.Bind(func(v bool) gox.Elem {
		return gox.Elem(func(__c gox.Cursor) (__e error) {
			ctx := __c.Context(); _ = ctx
			__e = __c.Init("button"); if __e != nil { return }
			{
//line remote.gox:534
				__e = __c.Set("class", class + map[bool]string{false: "", true: " on"}[v]); if __e != nil { return }
//line remote.gox:535
				__e = __c.Modify(doors.AClick{
				On: func(ctx context.Context, _ doors.RequestPointer) bool {
					p.r.patch(ctx, map[string]any{key: !get(p.r.state.Get().Settings)})
					return false
				},
			}); if __e != nil { return }
				__e = __c.Submit(); if __e != nil { return }
//line remote.gox:541
				__e = __c.Any(label); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
		return })
//line remote.gox:543
	})); if __e != nil { return }
	return })
//line remote.gox:544
}

//line remote.gox:546
func (p *remotePage) segments(key string, options []string, get func(Settings) string) gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
//line remote.gox:548
		current := doors.DeriveBeam(p.r.state, func(s RemoteState) string {
		return get(s.Settings)
	})

//line remote.gox:552
		__e = __c.Any(current.Bind(func(v string) gox.Elem {
		return gox.Elem(func(__c gox.Cursor) (__e error) {
			ctx := __c.Context(); _ = ctx
			__e = __c.Init("div"); if __e != nil { return }
			{
//line remote.gox:553
				__e = __c.Set("class", "segments"); if __e != nil { return }
				__e = __c.Submit(); if __e != nil { return }
//line remote.gox:554
				for _, option := range options {
					__e = __c.Init("button"); if __e != nil { return }
					{
//line remote.gox:556
						__e = __c.Set("class", map[bool]string{false: "", true: "on"}[option == v]); if __e != nil { return }
//line remote.gox:557
						__e = __c.Modify(doors.AClick{
						On: func(ctx context.Context, _ doors.RequestPointer) bool {
							p.r.patch(ctx, map[string]any{key: option})
							return false
						},
					}); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
//line remote.gox:563
						__e = __c.Any(option); if __e != nil { return }
					}
					__e = __c.Close(); if __e != nil { return }
				}
			}
			__e = __c.Close(); if __e != nil { return }
		return })
//line remote.gox:567
	})); if __e != nil { return }
	return })
//line remote.gox:568
}

type slider struct {
	door doors.Door
	format func(float64) string
	get func(Settings) float64
	key string
	label string
	max float64
	min float64
	r *Remote
	step float64
	touched atomic.Int64
}

//line remote.gox:583
func (s *slider) Main() gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
//line remote.gox:585
		value := doors.DeriveBeam(s.r.state, func(st RemoteState) float64 {
		return s.get(st.Settings)
	})
	value.Sub(ctx, func(ctx context.Context, v float64) bool {
		if time.Since(time.Unix(0, s.touched.Load())) > 2 * time.Second {
			s.door.Inner(ctx, s.input(v))
		}
		return false
	})

		__e = __c.Init("label"); if __e != nil { return }
		{
//line remote.gox:595
			__e = __c.Set("class", "slider"); if __e != nil { return }
			__e = __c.Submit(); if __e != nil { return }
			__e = __c.Init("span"); if __e != nil { return }
			{
//line remote.gox:596
				__e = __c.Set("class", "label"); if __e != nil { return }
				__e = __c.Submit(); if __e != nil { return }
				__e = __c.Init("span"); if __e != nil { return }
				{
					__e = __c.Submit(); if __e != nil { return }
//line remote.gox:597
					__e = __c.Any(s.label); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
//line remote.gox:598
				__e = __c.Any(value.Bind(func(v float64) gox.Elem {
				return gox.Elem(func(__c gox.Cursor) (__e error) {
					ctx := __c.Context(); _ = ctx
					__e = __c.Init("span"); if __e != nil { return }
					{
//line remote.gox:599
						__e = __c.Set("class", "dim"); if __e != nil { return }
						__e = __c.Submit(); if __e != nil { return }
//line remote.gox:599
						__e = __c.Any(s.format(v)); if __e != nil { return }
					}
					__e = __c.Close(); if __e != nil { return }
				return })
//line remote.gox:600
			})); if __e != nil { return }
			}
			__e = __c.Close(); if __e != nil { return }
//line remote.gox:602
			__e = (s.door).Proxy(__c, gox.Elem(func(__c gox.Cursor) (__e error) {
				ctx := __c.Context(); _ = ctx
				__e = __c.Init("div"); if __e != nil { return }
				{
					__e = __c.Submit(); if __e != nil { return }
				}
				__e = __c.Close(); if __e != nil { return }
			return })); if __e != nil { return }
		}
		__e = __c.Close(); if __e != nil { return }
	return })
//line remote.gox:604
}

//line remote.gox:606
func (s *slider) input(v float64) gox.Elem {
	return gox.Elem(func(__c gox.Cursor) (__e error) {
		ctx := __c.Context(); _ = ctx
		__e = __c.InitVoid("input"); if __e != nil { return }
		{
//line remote.gox:608
			__e = __c.Set("type", "range"); if __e != nil { return }
//line remote.gox:609
			__e = __c.Set("min", s.min); if __e != nil { return }
//line remote.gox:610
			__e = __c.Set("max", s.max); if __e != nil { return }
//line remote.gox:611
			__e = __c.Set("step", s.step); if __e != nil { return }
//line remote.gox:612
			__e = __c.Set("value", v); if __e != nil { return }
//line remote.gox:613
			__e = __c.Modify(doors.AInput{
			Race: doors.RaceLatest,
			On: func(ctx context.Context, r doors.RequestEvent[doors.InputEvent]) bool {
				if n := r.Event().Number; n != nil {
					s.touched.Store(time.Now().UnixNano())
					s.r.patch(ctx, map[string]any{s.key: *n})
				}
				return false
			},
		}); if __e != nil { return }
		}
		__e = __c.Submit(); if __e != nil { return }
	return })
//line remote.gox:623
}

func seconds(v float64) string {
	return strconv.FormatFloat(v, 'f', -1, 64) + " s"
}

func percent(v float64) string {
	return strconv.Itoa(int(v * 100 + 0.5)) + "%"
}

var _ gox.Comp = (*slider)(nil)
