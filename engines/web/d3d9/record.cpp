#include "record.h"

#include <cstdio>
#include <set>

static std::string num(long v) {
    return std::to_string(v);
}

static std::string hex(uint64_t v) {
    char b[32];
    snprintf(b, sizeof b, "%llx", static_cast<unsigned long long>(v));
    return b;
}

static std::string argName(DWORD a) {
    static const char *names[] = {"diffuse", "current", "texture", "tfactor", "specular", "temp", "constant"};
    std::string s = (a & D3DTA_SELECTMASK) < 7 ? names[a & D3DTA_SELECTMASK] : num(a & D3DTA_SELECTMASK);
    if (a & D3DTA_COMPLEMENT)
        s = "1-" + s;
    if (a & D3DTA_ALPHAREPLICATE)
        s += ".a";
    return s;
}

std::vector<uint32_t> d3dbc_samplers(const std::vector<DWORD> &code) {
    std::vector<uint32_t> out;
    for (size_t i = 1; i < code.size();) {
        DWORD tok = code[i], op = tok & 0xFFFF;
        if (op == 0xFFFF)
            break;
        if (op == 0xFFFE) {
            i += 1 + ((tok >> 16) & 0x7FFF);
            continue;
        }
        DWORD len = (tok >> 24) & 0xF;
        if (op == D3DSIO_DCL && i + 2 < code.size()) {
            DWORD reg = code[i + 2];
            DWORD type = ((reg >> 28) & 7) | ((reg >> 8) & 0x18);
            if (type == D3DSPR_SAMPLER)
                out.push_back(((code[i + 1] >> 27) & 0xF) << 16 | (reg & 0x7FF));
        }
        i += 1 + len;
    }
    return out;
}

static void noteOpcodes(const std::vector<DWORD> &code, const std::string &kind) {
    std::set<std::string> seen;
    for (size_t i = 1; i < code.size();) {
        DWORD tok = code[i], op = tok & 0xFFFF;
        if (op == 0xFFFF)
            break;
        if (op == 0xFFFE) {
            i += 1 + ((tok >> 16) & 0x7FFF);
            continue;
        }
        std::string key = num(op);
        if (op == D3DSIO_TEX)
            key += tok & (D3DSI_TEXLD_PROJECT) ? "p" : tok & D3DSI_TEXLD_BIAS ? "b" : "";
        if (op == D3DSIO_IFC || op == D3DSIO_BREAKC || op == D3DSIO_SETP)
            key += ":cmp" + num((tok >> 16) & 7);
        if (seen.insert(key).second)
            d3d9_note(kind + ".opcodes(unique shaders)", key);
        d3d9_note(kind + ".opcodes(instructions)", key);
        i += 1 + ((tok >> 24) & 0xF);
    }
}

void Recorder::shaderCreated(Device &, bool pixel, const std::vector<DWORD> &code, uint64_t hash) {
    std::string kind = pixel ? "ps" : "vs";
    d3d9_note("shader.create", kind + " v" + hex(code[0] & 0xFFFF));
    if (!shaders.insert(hash).second)
        return;
    d3d9_note("shader.unique", kind + " v" + hex(code[0] & 0xFFFF));
    noteOpcodes(code, kind);
    for (uint32_t s : d3dbc_samplers(code))
        d3d9_note(kind + ".sampler-dcl", "type=" + num(s >> 16));
}

static std::string samplerKey(const DeviceState &s, int i) {
    std::string tex = "none";
    if (auto *t = s.textures[i]) {
        if (t->GetType() == D3DRTYPE_VOLUMETEXTURE) {
            auto *v = static_cast<VolumeTexture *>(t);
            tex = "vol fmt=" + num(v->desc.Format);
        } else {
            auto *t2 = static_cast<Texture *>(t);
            tex = "2d fmt=" + num(t2->format) + (t2->usage & D3DUSAGE_RENDERTARGET ? " rt" : "") + " levels=" + num(t2->levels.size());
        }
    }
    const DWORD *ss = s.ss[i];
    return tex + " addr=" + num(ss[D3DSAMP_ADDRESSU]) + "," + num(ss[D3DSAMP_ADDRESSV]) + "," + num(ss[D3DSAMP_ADDRESSW]) + " filter=" + num(ss[D3DSAMP_MAGFILTER]) + "," +
           num(ss[D3DSAMP_MINFILTER]) + "," + num(ss[D3DSAMP_MIPFILTER]) + (ss[D3DSAMP_SRGBTEXTURE] ? " srgb" : "") +
           (ss[D3DSAMP_MIPMAPLODBIAS] ? " lodbias" : "") + (ss[D3DSAMP_BORDERCOLOR] ? " border=" + hex(ss[D3DSAMP_BORDERCOLOR]) : "");
}

void Recorder::draw(Device &device, const DrawCall &call) {
    const DeviceState &s = device.state;
    std::string prim = num(call.type) + (call.indices ? " indexedUP" : " UP");
    d3d9_note("draw.prim", prim);
    d3d9_note("draw.primitives", prim, call.primitives);
    d3d9_note("draw.vertices", prim, call.vertexCount);

    std::string vertex = s.decl ? "decl " + s.decl->key : "fvf=" + hex(s.fvf) + " size=" + num(d3d9_vertex_size(s.fvf));
    vertex += " stride=" + num(call.stride);
    d3d9_note("draw.vertex", vertex);

    std::string program;
    std::vector<int> stages;
    if (s.ps) {
        program = "ps";
        for (uint32_t smp : d3dbc_samplers(s.ps->code))
            stages.push_back(smp & 0xFFFF);
    } else {
        program = "fixed";
        for (int i = 0; i < 8 && s.tss[i][D3DTSS_COLOROP] != D3DTOP_DISABLE; i++) {
            const DWORD *t = s.tss[i];
            bool usesTex = false;
            for (DWORD a : {t[D3DTSS_COLORARG1], t[D3DTSS_COLORARG2], t[D3DTSS_ALPHAARG1], t[D3DTSS_ALPHAARG2]})
                usesTex |= (a & D3DTA_SELECTMASK) == D3DTA_TEXTURE;
            std::string combo = "s" + num(i) + " color=" + num(t[D3DTSS_COLOROP]) + "(" + argName(t[D3DTSS_COLORARG1]) + "," + argName(t[D3DTSS_COLORARG2]) +
                                ") alpha=" + num(t[D3DTSS_ALPHAOP]) + "(" + argName(t[D3DTSS_ALPHAARG1]) + "," + argName(t[D3DTSS_ALPHAARG2]) + ")";
            if (t[D3DTSS_TEXCOORDINDEX] != DWORD(i))
                combo += " tci=" + num(t[D3DTSS_TEXCOORDINDEX]);
            if (t[D3DTSS_TEXTURETRANSFORMFLAGS])
                combo += " ttf=" + num(t[D3DTSS_TEXTURETRANSFORMFLAGS]);
            if (t[D3DTSS_RESULTARG] != D3DTA_CURRENT)
                combo += " result=" + argName(t[D3DTSS_RESULTARG]);
            program += " | " + combo;
            if (usesTex && s.textures[i])
                stages.push_back(i);
            else if (usesTex)
                program += " (no texture bound)";
        }
    }
    program += s.vs ? " vs" : " fixed-vs";
    d3d9_note(s.ps ? "draw.program" : "draw.fixedfunction", program);

    std::string blend = s.rs[D3DRS_ALPHABLENDENABLE]
                            ? "src=" + num(s.rs[D3DRS_SRCBLEND]) + " dst=" + num(s.rs[D3DRS_DESTBLEND]) + " op=" + num(s.rs[D3DRS_BLENDOP]) +
                                  (s.rs[D3DRS_SEPARATEALPHABLENDENABLE] ? " separate-alpha" : "")
                            : "off";
    d3d9_note("draw.blend", blend);

    std::string samplers;
    for (int i : stages) {
        std::string k = samplerKey(s, i);
        d3d9_note("draw.sampler", k);
        samplers += " [" + num(i) + ":" + k + "]";
    }

    std::string misc;
    auto flag = [&](const char *name, D3DRENDERSTATETYPE rs, DWORD def) {
        if (s.rs[rs] != def)
            misc += std::string(" ") + name + "=" + num(s.rs[rs]);
    };
    bool depth = s.depth && s.rs[D3DRS_ZENABLE];
    misc += depth ? " Z" : "";
    if (depth)
        flag("zwrite", D3DRS_ZWRITEENABLE, TRUE);
    flag("cull", D3DRS_CULLMODE, D3DCULL_NONE);
    flag("fill", D3DRS_FILLMODE, D3DFILL_SOLID);
    flag("shade", D3DRS_SHADEMODE, D3DSHADE_GOURAUD);
    flag("alphatest", D3DRS_ALPHATESTENABLE, FALSE);
    if (s.rs[D3DRS_ALPHATESTENABLE]) {
        flag("alphafunc", D3DRS_ALPHAFUNC, D3DCMP_ALWAYS);
        flag("alpharef", D3DRS_ALPHAREF, 0);
    }
    bool xyz = !s.decl && !s.vs && (s.fvf & D3DFVF_POSITION_MASK) == D3DFVF_XYZ;
    if (xyz)
        flag("lighting", D3DRS_LIGHTING, FALSE);
    flag("fog", D3DRS_FOGENABLE, FALSE);
    flag("specular", D3DRS_SPECULARENABLE, FALSE);
    flag("srgbwrite", D3DRS_SRGBWRITEENABLE, FALSE);
    flag("colorwrite", D3DRS_COLORWRITEENABLE, 0xF);
    flag("stencil", D3DRS_STENCILENABLE, FALSE);
    flag("pointsprite", D3DRS_POINTSPRITEENABLE, FALSE);
    flag("aaline", D3DRS_ANTIALIASEDLINEENABLE, FALSE);
    flag("scissor", D3DRS_SCISSORTESTENABLE, FALSE);
    flag("clipplanes", D3DRS_CLIPPLANEENABLE, 0);
    if (call.type == D3DPT_POINTLIST)
        flag("pointsize", D3DRS_POINTSIZE, 0x3F800000);
    if (xyz) {
        D3DMATRIX identity = {};
        identity._11 = identity._22 = identity._33 = identity._44 = 1;
        for (int t : {int(D3DTS_WORLD), int(D3DTS_VIEW), int(D3DTS_PROJECTION)}) {
            auto it = s.transforms.find(t);
            if (it != s.transforms.end() && memcmp(&it->second, &identity, sizeof identity))
                misc += " xform" + num(t);
        }
    }
    d3d9_note("draw.misc", misc.empty() ? "default" : misc.substr(1));

    Surface *rt = s.rt[0];
    std::string target = rt == device.backBuffer ? "backbuffer" : rt ? "fmt=" + num(rt->desc.Format) + (rt->container ? " texture" : " surface") : "none";
    if (rt && (s.viewport.Width != rt->desc.Width || s.viewport.Height != rt->desc.Height || s.viewport.X || s.viewport.Y))
        target += " partial-viewport";
    d3d9_note("draw.target", target);

    d3d9_note("draw.full", prim + " | " + vertex + " | " + program + " | blend " + blend + " |" + samplers + " | " + misc + " | " + target);
}

void Recorder::clear(Device &device, DWORD flags, D3DCOLOR, float) {
    Surface *rt = device.state.rt[0];
    d3d9_note("clear", "flags=" + num(flags) + " target=" + (rt == device.backBuffer ? std::string("backbuffer") : rt ? "fmt=" + num(rt->desc.Format) : "none"));
}

void Recorder::unlocked(Device &, Surface *surface, DWORD) {
    d3d9_note("upload", "fmt=" + num(surface->desc.Format) + " pool=" + num(surface->desc.Pool) + " level=" + num(surface->level));
}

void Recorder::unlockedVolume(Device &, VolumeTexture *volume) {
    d3d9_note("upload", "volume fmt=" + num(volume->desc.Format));
}

void Recorder::stretch(Device &, Surface *, const RECT *srcRect, Surface *, const RECT *dstRect, D3DTEXTUREFILTERTYPE) {
    d3d9_note("stretch", std::string(srcRect ? "srcrect " : "") + (dstRect ? "dstrect" : ""));
}

void Recorder::readback(Device &, Surface *src, Surface *) {
    d3d9_note("readback", "fmt=" + num(src->desc.Format));
}

void Recorder::present(Device &) {}

static std::string quote(const std::string &s) {
    std::string out = "\"";
    for (char c : s) {
        if (c == '"' || c == '\\')
            out += '\\';
        out += c;
    }
    return out + "\"";
}

bool d3d9_write_notes(const std::string &path) {
    FILE *f = fopen(path.c_str(), "w");
    if (!f)
        return false;
    fputs("{", f);
    bool firstCategory = true;
    for (const auto &[category, keys] : d3d9_notes()) {
        fprintf(f, "%s\n %s: {", firstCategory ? "" : ",", quote(category).c_str());
        firstCategory = false;
        bool first = true;
        for (const auto &[key, n] : keys) {
            fprintf(f, "%s\n  %s: %ld", first ? "" : ",", quote(key).c_str(), n);
            first = false;
        }
        fputs("}", f);
    }
    fputs("\n}\n", f);
    fclose(f);
    return true;
}
