#include "CompilerTypes.h"
#include "MemoryBuffer.h"
#include "TreeFunctions.h"

#include <emscripten.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define CLOSE 0.00001
#define MAX_LOOPS 1048576
#define INVSQRT_MAGIC 0x5fe6eb50c7b537a9LL

typedef prjm_eval_exptreenode_t Node;
typedef prjm_eval_expr_func_t Func;

enum { VAL, REF };
enum { I_SIN, I_COS, I_TAN, I_ASIN, I_ACOS, I_ATAN, I_EXP, I_LOG, I_LOG10, I_ATAN2, I_POW, I_MEM, I_FALLBACK, IMPORTS };

EMSCRIPTEN_KEEPALIVE double jit_sin(double x) { return sin(x); }
EMSCRIPTEN_KEEPALIVE double jit_cos(double x) { return cos(x); }
EMSCRIPTEN_KEEPALIVE double jit_tan(double x) { return tan(x); }
EMSCRIPTEN_KEEPALIVE double jit_asin(double x) { return asin(x); }
EMSCRIPTEN_KEEPALIVE double jit_acos(double x) { return acos(x); }
EMSCRIPTEN_KEEPALIVE double jit_atan(double x) { return atan(x); }
EMSCRIPTEN_KEEPALIVE double jit_exp(double x) { return exp(x); }
EMSCRIPTEN_KEEPALIVE double jit_log(double x) { return log(x); }
EMSCRIPTEN_KEEPALIVE double jit_log10(double x) { return log10(x); }
EMSCRIPTEN_KEEPALIVE double jit_atan2(double y, double x) { return atan2(y, x); }
EMSCRIPTEN_KEEPALIVE double jit_pow(double x, double y) { return pow(x, y); }

EMSCRIPTEN_KEEPALIVE PRJM_EVAL_F *jit_mem(Node *n, PRJM_EVAL_F index) {
    PRJM_EVAL_F *addr = prjm_eval_memory_allocate(n->memory_buffer, (int32_t)(index + 0.0001));
    if (addr)
        return addr;
    n->value = .0;
    return &n->value;
}

EMSCRIPTEN_KEEPALIVE PRJM_EVAL_F *jit_fallback(Node *n, PRJM_EVAL_F *slot) {
    *slot = .0;
    PRJM_EVAL_F *p = slot;
    n->func(n, &p);
    return p;
}

EM_JS_DEPS(jit, "$addFunction,$removeFunction");

EM_JS(int, jit_instantiate, (const uint8_t *bytes, int size), {
    try {
        const e = wasmExports;
        const env = {memory: wasmMemory, sin: e.jit_sin, cos: e.jit_cos, tan: e.jit_tan, asin: e.jit_asin, acos: e.jit_acos, atan: e.jit_atan, exp: e.jit_exp,
                     log: e.jit_log, log10: e.jit_log10, atan2: e.jit_atan2, pow: e.jit_pow, mem: e.jit_mem, fallback: e.jit_fallback};
        const instance = new WebAssembly.Instance(new WebAssembly.Module(HEAPU8.subarray(bytes, bytes + size)), {env});
        return addFunction(instance.exports.run, 'd');
    } catch (error) {
        err('jit: ' + error.message);
        return -1;
    }
});

EM_JS(void, jit_release, (int fn), { removeFunction(fn); });

typedef struct {
    uint8_t *data;
    size_t size, capacity;
} Bytes;

static void put(Bytes *b, uint8_t v) {
    if (b->size == b->capacity) {
        b->capacity = b->capacity ? b->capacity * 2 : 4096;
        b->data = realloc(b->data, b->capacity);
    }
    b->data[b->size++] = v;
}

static void putBytes(Bytes *b, const void *p, size_t n) {
    for (size_t i = 0; i < n; i++)
        put(b, ((const uint8_t *)p)[i]);
}

static void uleb(Bytes *b, uint32_t v) {
    do {
        uint8_t byte = v & 127;
        v >>= 7;
        put(b, byte | (v ? 128 : 0));
    } while (v);
}

static void sleb(Bytes *b, int64_t v) {
    for (;;) {
        uint8_t byte = v & 127;
        v >>= 7;
        bool done = (v == 0 && !(byte & 64)) || (v == -1 && (byte & 64));
        put(b, byte | (done ? 0 : 128));
        if (done)
            return;
    }
}

static void name(Bytes *b, const char *s) {
    uleb(b, (uint32_t)strlen(s));
    putBytes(b, s, strlen(s));
}

static void section(Bytes *out, uint8_t id, Bytes *body) {
    put(out, id);
    uleb(out, (uint32_t)body->size);
    putBytes(out, body->data, body->size);
    body->size = 0;
}

typedef struct Slot {
    PRJM_EVAL_F value;
    struct Slot *next;
} Slot;

typedef struct {
    Bytes code;
    Slot *slots;
    int depth[3], max[3], base[3];
    bool failed;
} Compiler;

enum { F64, I32, I64 };

enum {
    OP_IF = 0x04, OP_ELSE = 0x05, OP_END = 0x0b, OP_BR = 0x0c, OP_BR_IF = 0x0d, OP_BLOCK = 0x02, OP_LOOP = 0x03, OP_CALL = 0x10, OP_DROP = 0x1a, OP_SELECT = 0x1b,
    OP_LOCAL_GET = 0x20, OP_LOCAL_SET = 0x21, OP_LOCAL_TEE = 0x22, OP_F64_LOAD = 0x2b, OP_F64_STORE = 0x39, OP_I32_CONST = 0x41, OP_I64_CONST = 0x42,
    OP_F64_CONST = 0x44, OP_I32_EQZ = 0x45, OP_I64_GT_S = 0x55, OP_I64_LE_S = 0x57, OP_F64_EQ = 0x61, OP_F64_NE = 0x62, OP_F64_LT = 0x63, OP_F64_GT = 0x64,
    OP_F64_LE = 0x65, OP_F64_GE = 0x66, OP_I32_SUB = 0x6b, OP_I32_AND = 0x71, OP_I32_OR = 0x72, OP_I64_SUB = 0x7d, OP_I64_REM_S = 0x81, OP_I64_AND = 0x83,
    OP_I64_OR = 0x84, OP_I64_SHR_U = 0x88, OP_F64_ABS = 0x99, OP_F64_NEG = 0x9a, OP_F64_CEIL = 0x9b, OP_F64_FLOOR = 0x9c, OP_F64_SQRT = 0x9f, OP_F64_ADD = 0xa0,
    OP_F64_SUB = 0xa1, OP_F64_MUL = 0xa2, OP_F64_DIV = 0xa3, OP_F64_CONVERT_I32_U = 0xb8, OP_F64_CONVERT_I64_S = 0xb9, OP_I64_REINTERPRET_F64 = 0xbd,
    OP_F64_REINTERPRET_I64 = 0xbf,
};

static const uint8_t valueType[] = {0x7c, 0x7f, 0x7e};

static void op(Compiler *c, uint8_t code) { put(&c->code, code); }

static void f64const(Compiler *c, double v) {
    op(c, OP_F64_CONST);
    putBytes(&c->code, &v, 8);
}

static void i32const(Compiler *c, const void *p) {
    op(c, OP_I32_CONST);
    sleb(&c->code, (int32_t)(uintptr_t)p);
}

static void i64const(Compiler *c, int64_t v) {
    op(c, OP_I64_CONST);
    sleb(&c->code, v);
}

static int local(Compiler *c, int type) {
    int index = c->depth[type]++;
    if (c->depth[type] > c->max[type])
        c->max[type] = c->depth[type];
    return c->base[type] + index;
}

static void release(Compiler *c, int type) { c->depth[type]--; }

static void localOp(Compiler *c, uint8_t code, int index) {
    op(c, code);
    uleb(&c->code, (uint32_t)index);
}

static void call(Compiler *c, int import) {
    op(c, OP_CALL);
    uleb(&c->code, (uint32_t)import);
}

static void truncSat(Compiler *c) {
    op(c, 0xfc);
    uleb(&c->code, 6);
}

static void closeTo(Compiler *c, uint8_t compare) {
    op(c, OP_F64_ABS);
    f64const(c, CLOSE);
    op(c, compare);
}

typedef enum { U_NONE, U_SIN, U_COS, U_TAN, U_ASIN, U_ACOS, U_ATAN, U_EXP, U_LOG, U_LOG10, U_SQRT, U_FLOOR, U_CEIL, U_ABS, U_SQR, U_NEG, U_BNOT, U_SIGN, U_INVSQRT } Unary;

typedef enum {
    B_NONE, B_ADD, B_SUB, B_MUL, B_DIV, B_MOD, B_OR, B_AND, B_EQUAL, B_NOTEQUAL, B_BELOW, B_ABOVE, B_BELOWEQ, B_ABOVEEQ, B_BAND, B_BOR, B_MIN, B_MAX, B_ATAN2, B_POW,
    B_SIGMOID
} Binary;

static Unary unary(Func *f) {
    if (f == prjm_eval_func_sin) return U_SIN;
    if (f == prjm_eval_func_cos) return U_COS;
    if (f == prjm_eval_func_tan) return U_TAN;
    if (f == prjm_eval_func_asin) return U_ASIN;
    if (f == prjm_eval_func_acos) return U_ACOS;
    if (f == prjm_eval_func_atan) return U_ATAN;
    if (f == prjm_eval_func_exp) return U_EXP;
    if (f == prjm_eval_func_log) return U_LOG;
    if (f == prjm_eval_func_log10) return U_LOG10;
    if (f == prjm_eval_func_sqrt) return U_SQRT;
    if (f == prjm_eval_func_floor) return U_FLOOR;
    if (f == prjm_eval_func_ceil) return U_CEIL;
    if (f == prjm_eval_func_abs) return U_ABS;
    if (f == prjm_eval_func_sqr) return U_SQR;
    if (f == prjm_eval_func_neg) return U_NEG;
    if (f == prjm_eval_func_bnot) return U_BNOT;
    if (f == prjm_eval_func_sign) return U_SIGN;
    if (f == prjm_eval_func_invsqrt) return U_INVSQRT;
    return U_NONE;
}

static Binary binary(Func *f) {
    if (f == prjm_eval_func_add) return B_ADD;
    if (f == prjm_eval_func_sub) return B_SUB;
    if (f == prjm_eval_func_mul) return B_MUL;
    if (f == prjm_eval_func_div) return B_DIV;
    if (f == prjm_eval_func_mod) return B_MOD;
    if (f == prjm_eval_func_bitwise_or) return B_OR;
    if (f == prjm_eval_func_bitwise_and) return B_AND;
    if (f == prjm_eval_func_equal) return B_EQUAL;
    if (f == prjm_eval_func_notequal) return B_NOTEQUAL;
    if (f == prjm_eval_func_below) return B_BELOW;
    if (f == prjm_eval_func_above) return B_ABOVE;
    if (f == prjm_eval_func_beloweq) return B_BELOWEQ;
    if (f == prjm_eval_func_aboveeq) return B_ABOVEEQ;
    if (f == prjm_eval_func_boolean_and_func) return B_BAND;
    if (f == prjm_eval_func_boolean_or_func) return B_BOR;
    if (f == prjm_eval_func_min) return B_MIN;
    if (f == prjm_eval_func_max) return B_MAX;
    if (f == prjm_eval_func_atan2) return B_ATAN2;
    if (f == prjm_eval_func_pow) return B_POW;
    if (f == prjm_eval_func_sigmoid) return B_SIGMOID;
    return B_NONE;
}

static Binary compound(Func *f) {
    if (f == prjm_eval_func_add_op) return B_ADD;
    if (f == prjm_eval_func_sub_op) return B_SUB;
    if (f == prjm_eval_func_mul_op) return B_MUL;
    if (f == prjm_eval_func_div_op) return B_DIV;
    if (f == prjm_eval_func_mod_op) return B_MOD;
    if (f == prjm_eval_func_bitwise_or_op) return B_OR;
    if (f == prjm_eval_func_bitwise_and_op) return B_AND;
    if (f == prjm_eval_func_pow_op) return B_POW;
    return B_NONE;
}

static bool isList(Node *n) { return n->func == prjm_eval_func_execute_list; }

static int kind(Node *n) {
    Func *f = n->func;
    if (f == prjm_eval_func_const || unary(f) || binary(f) || f == prjm_eval_func_boolean_and_op || f == prjm_eval_func_boolean_or_op)
        return VAL;
    if (isList(n)) {
        int k = VAL;
        for (prjm_eval_exptreenode_list_item_t *item = n->list; item; item = item->next)
            k = kind(item->expr);
        return k;
    }
    if (f == prjm_eval_func_if) {
        int a = kind(n->args[1]), b = kind(n->args[2]);
        return a == b ? a : REF;
    }
    if (f == prjm_eval_func_set || compound(f))
        return kind(n->args[0]);
    if (f == prjm_eval_func_exec2)
        return kind(n->args[1]);
    if (f == prjm_eval_func_exec3 && kind(n->args[0]) == VAL)
        return kind(n->args[2]);
    return REF;
}

static int emit(Compiler *c, Node *n);

static void load(Compiler *c) {
    op(c, OP_F64_LOAD);
    put(&c->code, 3);
    put(&c->code, 0);
}

static void value(Compiler *c, Node *n) {
    if (emit(c, n) == REF)
        load(c);
}

static void store(Compiler *c) {
    op(c, OP_F64_STORE);
    put(&c->code, 3);
    put(&c->code, 0);
}

static void materialize(Compiler *c, PRJM_EVAL_F *slot) {
    int t = local(c, F64);
    localOp(c, OP_LOCAL_SET, t);
    i32const(c, slot);
    localOp(c, OP_LOCAL_GET, t);
    store(c);
    i32const(c, slot);
    release(c, F64);
}

static void emitAs(Compiler *c, Node *n, int want, PRJM_EVAL_F *slot) {
    int k = emit(c, n);
    if (want == REF && k == VAL)
        materialize(c, slot);
    else if (want == VAL && k == REF)
        load(c);
}

static void pair(Compiler *c, Node **args) {
    if (emit(c, args[0]) == REF) {
        value(c, args[1]);
        int t = local(c, F64);
        localOp(c, OP_LOCAL_SET, t);
        load(c);
        localOp(c, OP_LOCAL_GET, t);
        release(c, F64);
    } else {
        value(c, args[1]);
    }
}

static void toInt(Compiler *c, int x) {
    localOp(c, OP_LOCAL_GET, x);
    truncSat(c);
}

static void applyBinary(Compiler *c, Binary b) {
    switch (b) {
    case B_ADD: op(c, OP_F64_ADD); return;
    case B_SUB: op(c, OP_F64_SUB); return;
    case B_MUL: op(c, OP_F64_MUL); return;
    case B_BELOW: op(c, OP_F64_LT); op(c, OP_F64_CONVERT_I32_U); return;
    case B_ABOVE: op(c, OP_F64_GT); op(c, OP_F64_CONVERT_I32_U); return;
    case B_BELOWEQ: op(c, OP_F64_LE); op(c, OP_F64_CONVERT_I32_U); return;
    case B_ABOVEEQ: op(c, OP_F64_GE); op(c, OP_F64_CONVERT_I32_U); return;
    case B_EQUAL: op(c, OP_F64_SUB); closeTo(c, OP_F64_LT); op(c, OP_F64_CONVERT_I32_U); return;
    case B_NOTEQUAL: op(c, OP_F64_SUB); closeTo(c, OP_F64_GT); op(c, OP_F64_CONVERT_I32_U); return;
    case B_ATAN2: call(c, I_ATAN2); return;
    default: break;
    }
    int y = local(c, F64), x = local(c, F64);
    localOp(c, OP_LOCAL_SET, y);
    localOp(c, OP_LOCAL_SET, x);
    switch (b) {
    case B_DIV:
        localOp(c, OP_LOCAL_GET, y);
        closeTo(c, OP_F64_LT);
        op(c, OP_IF), put(&c->code, valueType[F64]);
        f64const(c, 0);
        op(c, OP_ELSE);
        localOp(c, OP_LOCAL_GET, x);
        localOp(c, OP_LOCAL_GET, y);
        op(c, OP_F64_DIV);
        op(c, OP_END);
        break;
    case B_MOD: {
        int d = local(c, I64);
        toInt(c, y);
        localOp(c, OP_LOCAL_TEE, d);
        op(c, 0x50);
        op(c, OP_IF), put(&c->code, valueType[F64]);
        f64const(c, 0);
        op(c, OP_ELSE);
        toInt(c, x);
        localOp(c, OP_LOCAL_GET, d);
        op(c, OP_I64_REM_S);
        op(c, OP_F64_CONVERT_I64_S);
        op(c, OP_END);
        release(c, I64);
        break;
    }
    case B_OR:
    case B_AND:
        toInt(c, x);
        toInt(c, y);
        op(c, b == B_OR ? OP_I64_OR : OP_I64_AND);
        op(c, OP_F64_CONVERT_I64_S);
        break;
    case B_BAND:
    case B_BOR:
        localOp(c, OP_LOCAL_GET, x);
        closeTo(c, OP_F64_GT);
        localOp(c, OP_LOCAL_GET, y);
        closeTo(c, OP_F64_GT);
        op(c, b == B_BAND ? OP_I32_AND : OP_I32_OR);
        op(c, OP_F64_CONVERT_I32_U);
        break;
    case B_MIN:
    case B_MAX:
        localOp(c, OP_LOCAL_GET, x);
        localOp(c, OP_LOCAL_GET, y);
        localOp(c, OP_LOCAL_GET, x);
        localOp(c, OP_LOCAL_GET, y);
        op(c, b == B_MIN ? OP_F64_LT : OP_F64_GT);
        op(c, OP_SELECT);
        break;
    case B_POW: {
        localOp(c, OP_LOCAL_GET, x);
        closeTo(c, OP_F64_LT);
        localOp(c, OP_LOCAL_GET, y);
        f64const(c, 0);
        op(c, OP_F64_LT);
        op(c, OP_I32_AND);
        op(c, OP_IF), put(&c->code, valueType[F64]);
        f64const(c, 0);
        op(c, OP_ELSE);
        int r = local(c, F64);
        localOp(c, OP_LOCAL_GET, x);
        localOp(c, OP_LOCAL_GET, y);
        call(c, I_POW);
        localOp(c, OP_LOCAL_TEE, r);
        f64const(c, 0);
        localOp(c, OP_LOCAL_GET, r);
        localOp(c, OP_LOCAL_GET, r);
        op(c, OP_F64_EQ);
        op(c, OP_SELECT);
        release(c, F64);
        op(c, OP_END);
        break;
    }
    case B_SIGMOID: {
        int t = local(c, F64);
        f64const(c, 1);
        localOp(c, OP_LOCAL_GET, x);
        op(c, OP_F64_NEG);
        localOp(c, OP_LOCAL_GET, y);
        op(c, OP_F64_MUL);
        call(c, I_EXP);
        op(c, OP_F64_ADD);
        localOp(c, OP_LOCAL_TEE, t);
        closeTo(c, OP_F64_GT);
        op(c, OP_IF), put(&c->code, valueType[F64]);
        f64const(c, 1);
        localOp(c, OP_LOCAL_GET, t);
        op(c, OP_F64_DIV);
        op(c, OP_ELSE);
        f64const(c, 0);
        op(c, OP_END);
        release(c, F64);
        break;
    }
    default:
        c->failed = true;
    }
    release(c, F64);
    release(c, F64);
}

static void applyUnary(Compiler *c, Unary u) {
    static const int calls[] = {[U_SIN] = I_SIN, [U_COS] = I_COS, [U_TAN] = I_TAN, [U_ATAN] = I_ATAN, [U_EXP] = I_EXP};
    switch (u) {
    case U_SIN: case U_COS: case U_TAN: case U_ATAN: case U_EXP: call(c, calls[u]); return;
    case U_SQRT: op(c, OP_F64_ABS); op(c, OP_F64_SQRT); return;
    case U_FLOOR: op(c, OP_F64_FLOOR); return;
    case U_CEIL: op(c, OP_F64_CEIL); return;
    case U_ABS: op(c, OP_F64_ABS); return;
    case U_NEG: op(c, OP_F64_NEG); return;
    case U_BNOT: closeTo(c, OP_F64_LT); op(c, OP_F64_CONVERT_I32_U); return;
    default: break;
    }
    int v = local(c, F64);
    localOp(c, OP_LOCAL_SET, v);
    switch (u) {
    case U_SQR:
        localOp(c, OP_LOCAL_GET, v);
        localOp(c, OP_LOCAL_GET, v);
        op(c, OP_F64_MUL);
        break;
    case U_ASIN:
    case U_ACOS:
        localOp(c, OP_LOCAL_GET, v);
        f64const(c, -1);
        op(c, OP_F64_LT);
        localOp(c, OP_LOCAL_GET, v);
        f64const(c, 1);
        op(c, OP_F64_GT);
        op(c, OP_I32_OR);
        op(c, OP_IF), put(&c->code, valueType[F64]);
        f64const(c, 0);
        op(c, OP_ELSE);
        localOp(c, OP_LOCAL_GET, v);
        call(c, u == U_ASIN ? I_ASIN : I_ACOS);
        op(c, OP_END);
        break;
    case U_LOG:
    case U_LOG10:
        localOp(c, OP_LOCAL_GET, v);
        f64const(c, 0);
        op(c, OP_F64_LE);
        op(c, OP_IF), put(&c->code, valueType[F64]);
        f64const(c, 0);
        op(c, OP_ELSE);
        localOp(c, OP_LOCAL_GET, v);
        call(c, u == U_LOG ? I_LOG : I_LOG10);
        op(c, OP_END);
        break;
    case U_SIGN:
        f64const(c, 0);
        f64const(c, -1);
        f64const(c, 1);
        localOp(c, OP_LOCAL_GET, v);
        f64const(c, 0);
        op(c, OP_F64_LT);
        op(c, OP_SELECT);
        localOp(c, OP_LOCAL_GET, v);
        f64const(c, 0);
        op(c, OP_F64_EQ);
        op(c, OP_SELECT);
        break;
    case U_INVSQRT: {
        int half = local(c, F64), y = local(c, F64);
        localOp(c, OP_LOCAL_GET, v);
        f64const(c, .5);
        op(c, OP_F64_MUL);
        localOp(c, OP_LOCAL_SET, half);
        i64const(c, INVSQRT_MAGIC);
        localOp(c, OP_LOCAL_GET, v);
        op(c, OP_I64_REINTERPRET_F64);
        i64const(c, 1);
        op(c, OP_I64_SHR_U);
        op(c, OP_I64_SUB);
        op(c, OP_F64_REINTERPRET_I64);
        localOp(c, OP_LOCAL_TEE, y);
        f64const(c, 1.5);
        localOp(c, OP_LOCAL_GET, half);
        localOp(c, OP_LOCAL_GET, y);
        op(c, OP_F64_MUL);
        localOp(c, OP_LOCAL_GET, y);
        op(c, OP_F64_MUL);
        op(c, OP_F64_SUB);
        op(c, OP_F64_MUL);
        localOp(c, OP_LOCAL_TEE, y);
        f64const(c, 0);
        localOp(c, OP_LOCAL_GET, y);
        localOp(c, OP_LOCAL_GET, y);
        op(c, OP_F64_EQ);
        op(c, OP_SELECT);
        release(c, F64);
        release(c, F64);
        break;
    }
    default:
        c->failed = true;
    }
    release(c, F64);
}

static int fallback(Compiler *c, Node *n) {
    Slot *slot = calloc(1, sizeof *slot);
    slot->next = c->slots;
    c->slots = slot;
    i32const(c, n);
    i32const(c, &slot->value);
    call(c, I_FALLBACK);
    return REF;
}

static int emitAssign(Compiler *c, Node *n, Binary b) {
    if (emit(c, n->args[0]) == VAL) {
        if (b == B_NONE) {
            op(c, OP_DROP);
            value(c, n->args[1]);
        } else {
            value(c, n->args[1]);
            applyBinary(c, b);
        }
        return VAL;
    }
    int target = local(c, I32), v = local(c, F64);
    localOp(c, OP_LOCAL_SET, target);
    value(c, n->args[1]);
    localOp(c, OP_LOCAL_SET, v);
    localOp(c, OP_LOCAL_GET, target);
    if (b != B_NONE) {
        localOp(c, OP_LOCAL_GET, target);
        load(c);
    }
    localOp(c, OP_LOCAL_GET, v);
    if (b != B_NONE)
        applyBinary(c, b);
    store(c);
    localOp(c, OP_LOCAL_GET, target);
    release(c, F64);
    release(c, I32);
    return REF;
}

static int emitLoop(Compiler *c, Node *n) {
    int result = local(c, I32), count = local(c, I64);
    emitAs(c, n->args[0], REF, &n->value);
    localOp(c, OP_LOCAL_TEE, result);
    load(c);
    truncSat(c);
    localOp(c, OP_LOCAL_TEE, count);
    i64const(c, MAX_LOOPS);
    op(c, OP_I64_GT_S);
    op(c, OP_IF), put(&c->code, 0x40);
    i64const(c, MAX_LOOPS);
    localOp(c, OP_LOCAL_SET, count);
    op(c, OP_END);
    op(c, OP_BLOCK), put(&c->code, 0x40);
    op(c, OP_LOOP), put(&c->code, 0x40);
    localOp(c, OP_LOCAL_GET, count);
    i64const(c, 0);
    op(c, OP_I64_LE_S);
    op(c, OP_BR_IF), uleb(&c->code, 1);
    emitAs(c, n->args[1], REF, &n->value);
    localOp(c, OP_LOCAL_SET, result);
    localOp(c, OP_LOCAL_GET, count);
    i64const(c, 1);
    op(c, OP_I64_SUB);
    localOp(c, OP_LOCAL_SET, count);
    op(c, OP_BR), uleb(&c->code, 0);
    op(c, OP_END);
    op(c, OP_END);
    localOp(c, OP_LOCAL_GET, result);
    release(c, I64);
    release(c, I32);
    return REF;
}

static int emitWhile(Compiler *c, Node *n) {
    int result = local(c, I32), count = local(c, I32);
    op(c, OP_I32_CONST), sleb(&c->code, MAX_LOOPS);
    localOp(c, OP_LOCAL_SET, count);
    op(c, OP_LOOP), put(&c->code, 0x40);
    emitAs(c, n->args[0], REF, &n->value);
    localOp(c, OP_LOCAL_TEE, result);
    load(c);
    closeTo(c, OP_F64_GT);
    op(c, OP_IF), put(&c->code, 0x40);
    localOp(c, OP_LOCAL_GET, count);
    op(c, OP_I32_CONST), sleb(&c->code, 1);
    op(c, OP_I32_SUB);
    localOp(c, OP_LOCAL_TEE, count);
    op(c, OP_BR_IF), uleb(&c->code, 1);
    op(c, OP_END);
    op(c, OP_END);
    localOp(c, OP_LOCAL_GET, result);
    release(c, I32);
    release(c, I32);
    return REF;
}

static int emitNode(Compiler *c, Node *n) {
    Func *f = n->func;
    Node **a = n->args;
    if (f == prjm_eval_func_const) {
        f64const(c, n->value);
        return VAL;
    }
    if (f == prjm_eval_func_var) {
        i32const(c, n->var);
        return REF;
    }
    if (isList(n)) {
        int k = -1;
        for (prjm_eval_exptreenode_list_item_t *item = n->list; item; item = item->next) {
            if (k >= 0)
                op(c, OP_DROP);
            k = emit(c, item->expr);
        }
        if (k < 0) {
            f64const(c, 0);
            k = VAL;
        }
        return k;
    }
    if (f == prjm_eval_func_if) {
        int k = kind(n);
        value(c, a[0]);
        f64const(c, 0);
        op(c, OP_F64_NE);
        op(c, OP_IF), put(&c->code, valueType[k == REF ? I32 : F64]);
        emitAs(c, a[1], k, &n->value);
        op(c, OP_ELSE);
        emitAs(c, a[2], k, &n->value);
        op(c, OP_END);
        return k;
    }
    if (f == prjm_eval_func_set)
        return emitAssign(c, n, B_NONE);
    Binary b = compound(f);
    if (b)
        return emitAssign(c, n, b);
    if ((b = binary(f))) {
        pair(c, a);
        applyBinary(c, b);
        return VAL;
    }
    Unary u = unary(f);
    if (u) {
        value(c, a[0]);
        applyUnary(c, u);
        return VAL;
    }
    if (f == prjm_eval_func_boolean_and_op || f == prjm_eval_func_boolean_or_op) {
        bool isAnd = f == prjm_eval_func_boolean_and_op;
        value(c, a[0]);
        closeTo(c, isAnd ? OP_F64_GT : OP_F64_LT);
        op(c, OP_IF), put(&c->code, valueType[F64]);
        value(c, a[1]);
        closeTo(c, OP_F64_GT);
        op(c, OP_F64_CONVERT_I32_U);
        op(c, OP_ELSE);
        f64const(c, isAnd ? 0 : 1);
        op(c, OP_END);
        return VAL;
    }
    if (f == prjm_eval_func_mem) {
        int t = local(c, F64);
        value(c, a[0]);
        localOp(c, OP_LOCAL_SET, t);
        i32const(c, n);
        localOp(c, OP_LOCAL_GET, t);
        call(c, I_MEM);
        release(c, F64);
        return REF;
    }
    if (f == prjm_eval_func_exec2) {
        emit(c, a[0]);
        op(c, OP_DROP);
        return emit(c, a[1]);
    }
    if (f == prjm_eval_func_exec3 && kind(a[0]) == VAL) {
        emit(c, a[0]);
        op(c, OP_DROP);
        emit(c, a[1]);
        op(c, OP_DROP);
        return emit(c, a[2]);
    }
    if (f == prjm_eval_func_execute_loop)
        return emitLoop(c, n);
    if (f == prjm_eval_func_execute_while && isList(a[0]))
        return emitWhile(c, n);
    return fallback(c, n);
}

static int emit(Compiler *c, Node *n) {
    int k = emitNode(c, n);
    if (k != kind(n))
        c->failed = true;
    return k;
}

static void freeSlots(Slot *s) {
    while (s) {
        Slot *next = s->next;
        free(s);
        s = next;
    }
}

static bool body(Compiler *c, Node *program) {
    c->code.size = 0;
    freeSlots(c->slots);
    c->slots = NULL;
    memset(c->depth, 0, sizeof c->depth);
    memset(c->max, 0, sizeof c->max);
    if (emit(c, program) == REF)
        load(c);
    op(c, OP_END);
    return !c->failed;
}

static Bytes assemble(Compiler *c) {
    static const char *imports[] = {"sin", "cos", "tan", "asin", "acos", "atan", "exp", "log", "log10", "atan2", "pow", "mem", "fallback"};
    static const uint8_t importTypes[] = {0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 3};
    static const uint8_t types[] = {5, 0x60, 1, 0x7c, 1, 0x7c, 0x60, 2, 0x7c, 0x7c, 1, 0x7c, 0x60, 2, 0x7f, 0x7c, 1, 0x7f, 0x60, 2, 0x7f, 0x7f, 1, 0x7f, 0x60, 0, 1, 0x7c};
    Bytes out = {0}, s = {0};
    putBytes(&out, "\0asm\1\0\0\0", 8);
    putBytes(&s, types, sizeof types);
    section(&out, 1, &s);
    uleb(&s, IMPORTS + 1);
    name(&s, "env");
    name(&s, "memory");
    put(&s, 2), put(&s, 0), put(&s, 0);
    for (int i = 0; i < IMPORTS; i++) {
        name(&s, "env");
        name(&s, imports[i]);
        put(&s, 0);
        put(&s, importTypes[i]);
    }
    section(&out, 2, &s);
    put(&s, 1), put(&s, 4);
    section(&out, 3, &s);
    put(&s, 1);
    name(&s, "run");
    put(&s, 0), uleb(&s, IMPORTS);
    section(&out, 7, &s);
    Bytes fn = {0};
    int groups = (c->max[F64] > 0) + (c->max[I32] > 0) + (c->max[I64] > 0);
    uleb(&fn, groups);
    for (int t = 0; t < 3; t++)
        if (c->max[t]) {
            uleb(&fn, c->max[t]);
            put(&fn, valueType[t]);
        }
    putBytes(&fn, c->code.data, c->code.size);
    put(&s, 1);
    uleb(&s, (uint32_t)fn.size);
    putBytes(&s, fn.data, fn.size);
    free(fn.data);
    section(&out, 10, &s);
    free(s.data);
    return out;
}

typedef struct Program {
    struct projectm_eval_code *code;
    int fn, runs;
    Slot *slots;
    struct Program *next;
} Program;

static Program *programs[509];
static bool enabled = true;

EMSCRIPTEN_KEEPALIVE void jit_enable(int on) { enabled = on; }

static Program **bucket(struct projectm_eval_code *code) { return &programs[(uintptr_t)code / 8 % 509]; }

static void compile(Program *p) {
    Node *program = ((prjm_eval_program_t *)p->code)->program;
    Compiler c = {0};
    p->fn = -1;
    if (body(&c, program)) {
        c.base[F64] = 0;
        c.base[I32] = c.max[F64];
        c.base[I64] = c.max[F64] + c.max[I32];
        if (body(&c, program)) {
            Bytes module = assemble(&c);
            p->fn = jit_instantiate(module.data, (int)module.size);
            free(module.data);
        }
    }
    if (p->fn > 0)
        p->slots = c.slots;
    else
        freeSlots(c.slots);
    free(c.code.data);
}

PRJM_EVAL_F __real_projectm_eval_code_execute(struct projectm_eval_code *code);
void __real_projectm_eval_code_destroy(struct projectm_eval_code *code);

PRJM_EVAL_F __wrap_projectm_eval_code_execute(struct projectm_eval_code *code) {
    if (!enabled || !code || !((prjm_eval_program_t *)code)->program)
        return __real_projectm_eval_code_execute(code);
    Program **head = bucket(code), *p = *head;
    while (p && p->code != code)
        p = p->next;
    if (!p) {
        p = calloc(1, sizeof *p);
        p->code = code;
        p->next = *head;
        *head = p;
    }
    if (!p->fn && ++p->runs > 1)
        compile(p);
    if (p->fn > 0)
        return ((PRJM_EVAL_F(*)(void))(uintptr_t)p->fn)();
    return __real_projectm_eval_code_execute(code);
}

void __wrap_projectm_eval_code_destroy(struct projectm_eval_code *code) {
    for (Program **link = bucket(code); *link; link = &(*link)->next) {
        Program *p = *link;
        if (p->code != code)
            continue;
        if (p->fn > 0)
            jit_release(p->fn);
        freeSlots(p->slots);
        *link = p->next;
        free(p);
        break;
    }
    __real_projectm_eval_code_destroy(code);
}
