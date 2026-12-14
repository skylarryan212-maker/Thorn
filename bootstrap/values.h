/* Checked bootstrap runtime. The compiler, not this header, chooses types,
   operators, layouts, order, and references. Values returned from functions
   own one reference; arguments are borrowed and local slots own their data.
   Shared paths are copied at their first write, including nested fields. */
#ifndef THORN_BASELINE_H
#define THORN_BASELINE_H
#ifdef THORN_TASKS
#include "thorn.h"
#include "task_abi.h"
#endif
#include "thorn_rt.h"
#include <limits.h>
#ifdef THORN_NO_ALLOC
static inline void b_hot_exit(int *previous) { rt_hot_line=*previous; }
#endif

typedef struct BBox BBox;
typedef struct {
    union { int64_t n; double f; };
    Str s;
    BBox *box;
    bool real,wide,handoff;
} B;
struct BBox {
    int64_t refs, len, cap;
    B *items;
    bool map;
    size_t slots;
    int64_t *index;
};

static inline B b_i(int64_t x) { return (B){.n=x}; }
/* The type checker decides coercion. Keep the tag for recursive
   comparison of heterogeneous records/tuples and nested lists. */
static inline B b_f(double x) { return (B){.f=x,.real=true}; }
static inline B b_unsigned(uint64_t x) {
    B b={.wide=true};
    memcpy(&b.n,&x,sizeof x);
    return b;
}
static inline B b_s(Str s) { return (B){.s=s}; }
static inline B b_u(int64_t n, int line) {
    if (n < 0 || n > UINT8_MAX) rt_panic(line, "cannot convert %lld to u8 (0 to 255)",(long long)n);
    return b_i(n);
}
static inline int64_t b_len(B x) { return x.box ? x.box->len : 0; }
static B b_copy(B x) {
    if (x.box) x.box->refs = rt_len_add(x.box->refs, 1);
    retain_str(x.s);
    return x;
}
/* Ordinary arguments are borrowed at the ABI boundary. Only a proved
   last use transfers its owned reference into a non-borrowing parameter. */
static B b_pass(B *source) {
    B out=*source;
    *source=(B){0};
    out.handoff=true;
    return out;
}
static B b_argument(B value) {
    if (!value.handoff) return b_copy(value);
    value.handoff=false;
    return value;
}
static void b_drop(B *slot) {
    B x = *slot;
    *slot = (B){0};
    release_str(x.s);
    if (!x.box || --x.box->refs) return;
    for (int64_t i=0; i<x.box->len; ++i) b_drop(&x.box->items[i]);
    rt_free(x.box->index);
    rt_free(x.box->items);
    rt_free(x.box);
}
#define B_LOCAL B __attribute__((cleanup(b_drop)))
static void b_move(B *slot, B value) {
    b_drop(slot);
    *slot=value;
}
static void b_reserve(B *slot, int64_t extra) {
    BBox *old=slot->box;
    int64_t n=b_len(*slot), need=rt_len_add(n, extra);
    if (!old || old->refs>1) {
        BBox *q=rt_calloc(1,sizeof *q);
        q->refs=1;
        q->len=n;
        q->cap=rt_grow(0,need);
        q->items=rt_alloc(rt_array_bytes(0,q->cap,sizeof(B)));
        for (int64_t i=0;i<n;++i) q->items[i]=b_copy(old->items[i]);
        if (old) {
            q->map=old->map;
            if (old->slots) {
                q->slots=old->slots;
                size_t bytes=rt_array_bytes(0,q->slots,sizeof *q->index);
                q->index=rt_alloc(bytes);
                memcpy(q->index,old->index,bytes);
            }
            --old->refs;
        }
        slot->box=q;
    } else if (need>old->cap) {
        old->cap=rt_grow(old->cap,need);
        old->items=rt_realloc(old->items,rt_array_bytes(0,old->cap,sizeof(B)));
    }
}
static B b_push(B *slot, B x) {
    b_reserve(slot,1);
    slot->box->items[slot->box->len++]=b_copy(x);
    return (B){0};
}
static B b_pop(B *slot, int line) {
    if (!b_len(*slot)) rt_panic(line,"pop from an empty list");
    b_reserve(slot,0);
    return slot->box->items[--slot->box->len];
}
static B *b_at(B *slot, int64_t index, int line) {
    int64_t i=rt_index(index,b_len(*slot),line);
    b_reserve(slot,0);
    return &slot->box->items[i];
}
static B b_get(B x,int64_t index,int line) {
    int64_t i=rt_index(index,b_len(x),line);
    return b_copy(x.box->items[i]);
}
static B b_slice(B x,bool lo,int64_t i,bool hi,int64_t j) {
    int64_t a,b;
    slice_bounds(b_len(x),lo,i,hi,j,&a,&b);
    B r={0};
    for (int64_t k=a;k<b;++k) b_push(&r,x.box->items[k]);
    return r;
}
static B b_repeat(B x,int64_t n) {
    B r={0};
    if (n<=0 || !b_len(x)) return r;
    b_reserve(&r,rt_mul(b_len(x),n,0));
    for (int64_t i=0;i<n;++i)
        for (int64_t j=0;j<b_len(x);++j) b_push(&r,x.box->items[j]);
    return r;
}
/* The caller pins the RHS across detachment, including x += x. */
static void b_extend(B *slot, B y) {
    int64_t extra=b_len(y);
    if (!extra) return;
    b_reserve(slot,extra);
    for (int64_t i=0;i<extra;++i)
        slot->box->items[slot->box->len++]=b_copy(y.box->items[i]);
}
static B b_cat(B x,B y) {
    B r=b_copy(x);
    for (int64_t i=0;i<b_len(y);++i) b_push(&r,y.box->items[i]);
    return r;
}
static B b_reverse(B x) {
    B r={0};
    for (int64_t i=b_len(x);i>0;--i) b_push(&r,x.box->items[i-1]);
    return r;
}
static int64_t b_find(B xs,B key,int step);
static bool b_eq(B x,B y) {
    if (x.real || y.real) return x.real && y.real && x.f==y.f;
    if (x.n!=y.n || !str_eq(x.s,y.s) || b_len(x)!=b_len(y)) return false;
    if (x.box==y.box || !b_len(x)) return true;
    if (x.box->map || y.box->map) {
        if (!(x.box->map && y.box->map)) return false;
        for (int64_t i=0;i<b_len(x);i+=2) {
            int64_t j=b_find(y,x.box->items[i],2);
            if (j<0 || !b_eq(x.box->items[i+1],y.box->items[j+1])) return false;
        }
        return true;
    }
    for (int64_t i=0;i<b_len(x);++i)
        if (!b_eq(x.box->items[i],y.box->items[i])) return false;
    return true;
}

/* Scalar and structural tuple keys must respect b_eq, including
   recursively nested tuples and equal signed zeroes. */
static uint64_t b_hash_key(B key) {
    uint64_t h=(key.real?hash_float(key.f):hash_int(key.n))^hash_str(key.s);
    for (int64_t i=0;i<b_len(key);++i)
        h=rt_mix(h^b_hash_key(key.box->items[i])^(uint64_t)i);
    return h;
}
/* Keep larger maps' ordered pairs as the source of
   truth, plus an open-addressed index of key positions plus 1 at <= 1/2
   load. Keep positions in sync with the ordered array on removal. */
static size_t b_probe(BBox *m,B key) {
    size_t mask=m->slots-1;
    size_t h=b_hash_key(key)&mask;
    while (m->index[h] && !b_eq(m->items[m->index[h]-1],key))
        h=(h+1)&mask;
    return h;
}
static void b_index(BBox *m) {
    m->map=true;
    /* Removing keys compacts the pairs but keeps an existing index.
       Once indexed, also record insertions below the initial threshold. */
    if (!m->slots && m->len<=32) return;
    if ((size_t)m->len>m->slots) {
        size_t n=m->slots?m->slots:32;
        while (n<(size_t)m->len) {
            if (n>SIZE_MAX/2) rt_panic(0,"map too large");
            n*=2;
        }
        rt_free(m->index);
        m->index=rt_calloc(n,sizeof *m->index);
        m->slots=n;
        for (int64_t j=0;j<m->len;j+=2)
            m->index[b_probe(m,m->items[j])]=j+1;
    } else {
        m->index[b_probe(m,m->items[m->len-2])]=m->len-1;
    }
}
static int64_t b_find(B xs,B key,int step) {
    if (step==2 && xs.box && xs.box->slots)
        return xs.box->index[b_probe(xs.box,key)]-1;
    for (int64_t i=0;i<b_len(xs);i+=step)
        if (b_eq(xs.box->items[i],key)) return i;
    return -1;
}
static B b_lookup(B map,B key,int line) {
    int64_t i=b_find(map,key,2);
    if (i<0) rt_panic(line,"key not found");
    return b_get(map,i+1,line);
}
/* Borrowed paths for the left operand: an abandoned store must never
   materialize even an outer map entry. Only the final store inserts. */
static B b_peek(B list,int64_t pos,int line) {
    int64_t i=rt_index(pos,b_len(list),line);
    return list.box->items[i];
}
static B b_peek_map(B map,B key) {
    int64_t i=b_find(map,key,2);
    return i<0 ? (B){0} : map.box->items[i+1];
}

/* Consume the payload and retain it in exactly one arm. */
static B b_result(B value,bool failed) {
    B out=b_i(failed);
    b_push(&out,value);
    b_drop(&value);
    return out;
}
static B b_converted(B value,Str reason) {
    if (!reason) return b_result(value,false);
    return b_result(b_s(reason),true);
}
static B b_try_float(B text,int line) {
    Str error=NULL;
    double v=rt_parse_float_e(text.s,line,&error);
    return b_result(error ? b_s(error) : b_f(v),error!=NULL);
}
static B b_try_f2i(B x,int line) {
    Str error=NULL;
    int64_t v=rt_int_f(x.f,line,&error);
    return b_result(error ? b_s(error) : b_i(v),error!=NULL);
}
static B b_try_int(B text,int64_t radix,int line) {
    Str error=NULL;
    int64_t v=rt_parse_int_base_e(text.s,radix,line,&error);
    return b_result(error ? b_s(error) : b_i(v),error!=NULL);
}
static B b_take_owned(B *x) {
    B value=*x;
    *x=(B){0};
    return value;
}
#ifdef B_HAS_ABI
#include "thorn.h"
#include "thorn_copy.h"
static B b_native_text(ThornResult value) {
    Str copy=th_copy_result(&value);
    return b_result(b_s(copy),!value.ok);
}
#ifdef THORN_TASKS
static ThornF32View b_native_input(B x);

/* Numeric tasks use counted float bytes end to end, not UTF-8.
   Each owner/worker expands the bytes into boxes in its own heap. */
static B b_worker_f32_values(ThornView raw) {
    B row={0};
    const size_t n=raw.len/sizeof(float);
    if (n) {
        b_reserve(&row,(int64_t)n);
        for (size_t i=0;i<n;++i) {
            float value;
            memcpy(&value,raw.data+i*sizeof value,sizeof value);
            row.box->items[row.box->len++]=b_f(value);
        }
    }
    return row;
}
static ThornResult b_worker_f32_reply(B row) {
    ThornF32View data=b_native_input(row);
    ThornResult reply=th_task_copy(true,(ThornView){(const char*)data.data,data.len*sizeof(float)});
    if (data.data) rt_free((void*)data.data);
    return reply;
}

/* The bootstrap boxes even scalar-only aggregates and closure environments.
   Rebuild these on the worker rather than retaining the owner's box: its
   reference count is not atomic. The checker rejects all managed fields. */
static B b_worker_capture(B source) {
    if (source.s || source.handoff || (source.box && source.box->map))
        rt_panic(0,"invalid worker capture");
    if (!source.box) return source;
    B local=source;
    local.box=NULL;
    b_reserve(&local,source.box->len);
    for (int64_t i=0;i<source.box->len;i++)
        local.box->items[local.box->len++]=b_worker_capture(source.box->items[i]);
    return local;
}
static B b_worker_map_impl(B batch,int64_t workers,int64_t depth,int64_t timeout,
                           ThornJob job,const void *ctx,bool numeric) {
    int64_t n=b_len(batch);
    ThornView *inputs=n?rt_calloc((size_t)n,sizeof(ThornView)):NULL;
    ThornResult *results=n?rt_calloc((size_t)n,sizeof(ThornResult)):NULL;
    for (int64_t j=0;j<n;++j) {
        if (numeric) {
            ThornF32View row=b_native_input(batch.box->items[j]);
            inputs[j]=(ThornView){(const char*)row.data,row.len*sizeof(float)};
        } else {
            Str s=batch.box->items[j].s;
            inputs[j]=(ThornView){str_ptr(s),(size_t)str_bytes(s)};
        }
    }
    ThornResult reply=th_task_map(inputs,n,workers,depth,timeout,job,ctx,results);
    B result={0};
    if (!reply.ok) result=b_native_text(reply);
    else {
        B values={0};
        for (int64_t j=0;j<n;++j) {
            ThornResult *reply=&results[j];
            B_LOCAL item=numeric ? b_worker_f32_values((ThornView){reply->data,reply->len})
                                 : b_s(th_copy_result(reply));
            if (numeric && reply->release) reply->release(reply->data);
            b_push(&values,item);
        }
        result=b_result(values,false);
    }
    if (numeric)
        for (int64_t j=0;j<n;++j)
            if (inputs[j].data) rt_free((void*)inputs[j].data);
    rt_free(results);
    rt_free(inputs);
    return result;
}
static B b_worker_map(B batch,int64_t workers,int64_t depth,int64_t timeout,
                      ThornJob job,const void *ctx) {
    return b_worker_map_impl(batch,workers,depth,timeout,job,ctx,false);
}
static B b_worker_map_f32(B batch,int64_t workers,int64_t depth,int64_t timeout,
                          ThornJob job,const void *ctx) {
    return b_worker_map_impl(batch,workers,depth,timeout,job,ctx,true);
}
#endif
static ThornU8View b_bytes_input(B x) {
    int64_t n=b_len(x);
    uint8_t *p=n ? rt_alloc(rt_array_bytes(0,n,sizeof(uint8_t))) : NULL;
    for (int64_t i=0;i<n;++i) p[i]=(uint8_t)x.box->items[i].n;
    return (ThornU8View){p,(size_t)n};
}
static B b_bytes_output(ThornU8Result result) {
    const uint8_t *ptr=result.values.data;
    size_t n=result.values.len;
    B data={0};
    if (!result.ok) {
        ThornResult message={false,result.error.data,result.error.len,NULL};
        data=b_s(th_copy_result(&message));
    } else if (n>PTRDIFF_MAX/sizeof(B) || (n && !ptr)) {
        static const char why[]="invalid u8 buffer returned by native function";
        data=b_s(str_new(why,sizeof why-1));
        result.ok=false;
    } else if (n) {
        b_reserve(&data,(int64_t)n);
        for (size_t i=0;i<n;++i) data.box->items[data.box->len++]=b_i(ptr[i]);
    }
    if (result.release) result.release(ptr);
    return b_result(data,!result.ok);
}
static ThornF32View b_native_input(B x) {
    int64_t n=b_len(x);
    float *p=n ? rt_alloc(rt_array_bytes(0,n,sizeof(float))) : NULL;
    for (int64_t i=0;i<n;++i) p[i]=(float)x.box->items[i].f;
    return (ThornF32View){p,(size_t)n};
}
static B b_native_output(ThornF32Result result) {
    const float *ptr=result.values.data;
    size_t n=result.values.len;
    B data={0};
    if (!result.ok) {
        ThornResult message={false,result.error.data,result.error.len,NULL};
        data=b_s(th_copy_result(&message));
    } else if (n>(size_t)INT64_MAX || n>PTRDIFF_MAX/sizeof(float) ||
               n>PTRDIFF_MAX/sizeof(B) ||
               (n && (!ptr || (uintptr_t)ptr % _Alignof(float)))) {
        static const char why[]="invalid f32 buffer returned by native function";
        data=b_s(str_new(why,sizeof why-1));
        result.ok=false;
    } else if (n) {
        b_reserve(&data,(int64_t)n);
        for (size_t i=0;i<n;++i) data.box->items[data.box->len++]=b_f(ptr[i]);
    }
    if (result.release) result.release(ptr);
    return b_result(data,!result.ok);
}
#endif
static B b_try_write(B path,B text,int line) {
    Str error=NULL;
    bool ok=rt_write_file_e(path.s,text.s,line,&error);
    return b_result(b_s(error),!ok);
}
#ifdef THORN_SOURCE_IO
/* A source file must be UTF-8. Check the original host bytes before
   exposing them as text to the compiler, not after character slicing. */
static bool b_valid_source(Str input) {
    const unsigned char *p=(const unsigned char *)str_ptr(input);
    int64_t i=0,n=str_bytes(input);
    while (i<n) {
        unsigned lead=p[i++];
        if (lead<128) continue;
        if (lead<0xc2 || lead>0xf4) return false;
        int width=lead<0xe0?1:lead<0xf0?2:3;
        if (n-i<width) return false;
        if ((lead==0xe0 && p[i]<0xa0) || (lead==0xed && p[i]>=0xa0) ||
            (lead==0xf0 && p[i]<0x90) || (lead==0xf4 && p[i]>=0x90)) return false;
        for (int j=0;j<width;++j)
            if ((p[i++]&0xc0)!=0x80) return false;
    }
    return true;
}
#endif
static B b_try_read(B path,int line) {
    Str error=NULL;
    Str v=rt_read_file_e(path.s,line,&error);
#ifdef THORN_SOURCE_IO
    if (!error && !b_valid_source(v)) {
        release_str(v);
        const char *why="invalid UTF-8";
        return b_result(b_s(str_new(why,(int64_t)strlen(why))),true);
    }
#endif
    return b_result(b_s(error ? error : v),error!=NULL);
}
static B b_try_char(B text,B pos,int line) {
    Str error=NULL;
    Str v=str_at_e(text.s,pos.n,line,&error);
    return b_result(b_s(error ? error : v),error!=NULL);
}
static B b_try_index(B list,B pos,int line) {
    Str error=NULL;
    int64_t i=rt_index_e(pos.n,b_len(list),line,&error);
    return b_result(error ? b_s(error) : b_copy(list.box->items[i]),error!=NULL);
}
static B b_try_map(B map,B key,int kind) {
    int64_t i=b_find(map,key,2);
    if (i>=0) return b_result(b_copy(map.box->items[i+1]),false);
    Str error=NULL;
    sb_adds(&error,"key not found: ");
    if (kind==1) repr_str(&error,key.s);
    else if (kind==2) repr_bool(&error,key.n);
    else repr_int(&error,key.n);
    return b_result(b_s(error),true);
}
static B b_default(B map,B key,B fallback,int line) {
    int64_t i=b_find(map,key,2);
    return i<0 ? b_copy(fallback) : b_get(map,i+1,line);
}
static B b_column(B map,int offset) {
    B out={0};
    for (int64_t i=offset;i<b_len(map);i+=2)
        b_push(&out,map.box->items[i]);
    return out;
}
static B *b_insert(B *map,B key) {
    int64_t i=b_find(*map,key,2);
    if (i<0) {
        i=b_len(*map);
        b_push(map,key);
        b_push(map,(B){0});
        b_index(map->box);
    } else b_reserve(map,0);
    return &map->box->items[i+1];
}
static B b_take(B *slot,B key,bool map,int line) {
    int64_t i=map ? b_find(*slot,key,2) : rt_index(key.n,b_len(*slot),line);
    if (i<0) rt_panic(line,"key not found");
    b_reserve(slot,0);
    BBox *q=slot->box;
    B out=q->items[i+map];
    if (map && q->slots) {
        /* Repair only the affected linear-probe cluster before dropping
           any keys. At <= 1/2 load an empty slot always ends the walk.
           Each entry can only move into an earlier hole or stay put. */
        size_t mask=q->slots-1;
        int64_t *index=q->index;
        size_t h=b_probe(q,q->items[i]);
        index[h]=0;
        for (size_t j=(h+1)&mask; index[j]; j=(j+1)&mask) {
            int64_t pos=index[j];
            index[j]=0;
            index[b_probe(q,q->items[pos-1])]=pos;
        }
        /* The ordered pairs after the removed one slide down by two.
           Fix their positions without rehashing every key in the map. */
        for (size_t j=0;j<q->slots;++j)
            index[j]-=2*(index[j]>i+1);
    }
    if (map) b_drop(&q->items[i]);
    q->len-=1+map;
    memmove(q->items+i,q->items+i+1+map,rt_array_bytes(0,q->len-i,sizeof(B)));
    return out;
}
/* Sets share maps' ordered index. Values are unit (no references). */
static B b_set(B xs) {
    B out={0};
    for (int64_t i=0;i<b_len(xs);++i) b_insert(&out,xs.box->items[i]);
    return out;
}
static B b_change_set(B *slot,B key,bool add,int line) {
    if (add) b_insert(slot,key);
    else if (b_find(*slot,key,2)>=0) b_take(slot,key,true,line);
    return (B){0};
}
static B b_splice(B *slot,int64_t i,B item) {
    int64_t len=b_len(*slot);
    i=i<0 ? (i < -len ? 0 : i+len) : (i>len ? len : i);
    b_reserve(slot,1);
    BBox *q=slot->box;
    memmove(q->items+i+1,q->items+i,rt_array_bytes(0,len-i,sizeof(B)));
    q->items[i]=b_copy(item);
    ++q->len;
    return (B){0};
}
static B b_transpose(B grid) {
    B out={0};
    if (!b_len(grid)) return out;
    int64_t width=b_len(grid.box->items[0]);
    for (int64_t i=1; i<b_len(grid); ++i) {
        int64_t n=b_len(grid.box->items[i]);
        if (n<width) width=n;
    }
    for (int64_t j=0; j<width; ++j) {
        B_LOCAL column={0};
        for (int64_t i=0; i<b_len(grid); ++i)
            b_push(&column,grid.box->items[i].box->items[j]);
        b_push(&out,column);
    }
    return out;
}
static B b_root(B *slot,int line) {
    if (!slot) rt_panic(line,"top-level value not initialized");
    return b_copy(*slot);
}
static B b_histogram(B xs,bool unique,int line) {
    B_LOCAL counts={0};
    for (int64_t i=0;i<b_len(xs);++i) {
        B *n=b_insert(&counts,xs.box->items[i]);
        n->n=rt_add(n->n,1,line);
    }
    return unique ? b_column(counts,0) : b_copy(counts);
}
static B b_range(int64_t lo,int64_t hi,int64_t step) {
    B r={0};
    if (!step) rt_panic(0,"range step cannot be zero");
    int64_t count=rt_range_len(lo,hi,step),v=lo;
    if (count<0) rt_panic(0,"range too large");
    for (int64_t i=0;i<count;++i) {
        b_push(&r,b_i(v));
        rt_range_next(&v,step,hi);
    }
    return r;
}
static B b_fsum(B xs) {
    double result=0;
    for (int64_t i=0; i<b_len(xs); ++i) result+=xs.box->items[i].f;
    return b_f(result);
}
static B b_sum(B xs,int line) {
    int64_t acc=0;
    for (int64_t i=0;i<b_len(xs);++i)
        acc=rt_add(acc,xs.box->items[i].n,line);
    return b_i(acc);
}
static B b_split(RtStrs strings) {
    B x={0};
    for (int64_t i=0;i<strings.n;++i) {
        b_push(&x,b_s(strings.p[i]));
        release_str(strings.p[i]);
    }
    rt_free(strings.p);
    return x;
}
static B b_join(B strings,Str sep) {
    Str result=NULL;
    for (int64_t i=0;i<b_len(strings);++i) {
        if (i) str_append(&result,sep);
        str_append(&result,strings.box->items[i].s);
    }
    return b_s(result);
}
static B b_args(void) {
    B r={0};
    for (int i=1;i<rt_argc;++i) {
        B_LOCAL x=b_s(str_new(rt_argv[i],(int64_t)strlen(rt_argv[i])));
        b_push(&r,x);
    }
    return r;
}
static B b_pairs(B a,B b,int mode) {
    B out={0};
    int64_t count=b_len(a);
    if (mode==1) count/=2;
    else if (mode==2 && b_len(b)<count) count=b_len(b);
    for (int64_t i=0;i<count;++i) {
        B pair={0};
        if (mode==0) {
            b_push(&pair,b_i(i));
            b_push(&pair,a.box->items[i]);
        } else if (mode==1) {
            b_push(&pair,a.box->items[2*i]);
            b_push(&pair,a.box->items[2*i+1]);
        } else {
            b_push(&pair,a.box->items[i]);
            b_push(&pair,b.box->items[i]);
        }
        b_push(&out,pair);
        b_drop(&pair);
    }
    return out;
}
/* Only ordered, homogeneous element types reach here. */
static int b_compare(B a,B b) {
    if (a.real || b.real) return (a.f>b.f)-(a.f<b.f);
    if (a.wide || b.wide) return ((uint64_t)a.n>(uint64_t)b.n)-((uint64_t)a.n<(uint64_t)b.n);
    if (a.s || b.s) return cmp_str(a.s,b.s);
    if (!a.box && !b.box) return (a.n>b.n)-(a.n<b.n);
    for (int64_t i=0;i<b_len(a) && i<b_len(b);++i) {
        int r=b_compare(a.box->items[i],b.box->items[i]);
        if (r) return r;
    }
    return (b_len(a)>b_len(b))-(b_len(a)<b_len(b));
}
/* Match the stable permutation and tie semantics of the seed, including
   the insertion leaf and early merge check for partially ordered floats. */
static void b_permute(const B *keys,int64_t *order,int64_t *tmp,int64_t n) {
    if (n<=16) {
        for (int64_t i=1;i<n;++i) {
            int64_t at=i,item=order[i];
            while (at && b_compare(keys[order[at-1]],keys[item])>0) {
                order[at]=order[at-1];
                --at;
            }
            order[at]=item;
        }
        return;
    }
    int64_t half=n/2;
    b_permute(keys,order,tmp,half);
    b_permute(keys,order+half,tmp,n-half);
    if (b_compare(keys[order[half-1]],keys[order[half]])<=0) return;
    int64_t left=0,right=half;
    for (int64_t i=0;i<n;++i) {
        bool take=right==n || (left<half && b_compare(keys[order[left]],keys[order[right]])<=0);
        tmp[i]=order[take ? left++ : right++];
    }
    memcpy(order,tmp,rt_array_bytes(0,n,sizeof(*tmp)));
}
static void b_order(B *keys,B items) {
    int64_t n=b_len(items);
    if (n<2) { b_move(keys,b_copy(items)); return; }
    size_t bytes=rt_array_bytes(0,n,sizeof(int64_t));
    int64_t *order=rt_alloc(bytes),*tmp=rt_alloc(bytes);
    for (int64_t i=0;i<n;++i) order[i]=i;
    b_permute(keys->box->items,order,tmp,n);
    B out={0};
    for (int64_t i=0;i<n;++i) b_push(&out,items.box->items[order[i]]);
    rt_free(tmp);
    rt_free(order);
    b_move(keys,out);
}
static B b_sort(B xs) {
    B result=b_copy(xs);
    b_order(&result,xs);
    return result;
}
static void b_swap(B *x,B *y) { B tmp=*x;*x=*y;*y=tmp; }
static B b_enqueue(B *slot,B x) {
    b_push(slot,x);
    B *a=slot->box->items;
    for (int64_t i=b_len(*slot)-1;i>0;i=(i-1)/2) {
        int64_t p=(i-1)/2;
        if (b_compare(a[i],a[p])>=0) break;
        b_swap(a+i,a+p);
    }
    return (B){0};
}
static B b_dequeue(B *slot,int line) {
    if (!b_len(*slot)) rt_panic(line,"heappop from an empty list");
    b_reserve(slot,0);
    B *a=slot->box->items;
    int64_t n=--slot->box->len;
    b_swap(a,a+n);
    for (int64_t i=0;i<n/2;) {
        int64_t child=2*i+1;
        if (child+1<n && b_compare(a[child+1],a[child])<0) ++child;
        if (b_compare(a[i],a[child])<=0) break;
        b_swap(a+i,a+child);
        i=child;
    }
    return a[n];
}
static B b_best(B keys,B items,bool high,int line) {
    if (b_len(items)==0) rt_panic(line,"%s of empty list",high?"max":"min");
    int64_t best=0;
    for (int64_t i=1;i<b_len(items);++i) {
        int cmp=b_compare(keys.box->items[i],keys.box->items[best]);
        if (high ? cmp>0 : cmp<0) best=i;
    }
    return b_get(items,best,line);
}
static B b_panic(B x,int line) {
    rt_panic(line,"%.*s",(int)(str_bytes(x.s)>INT_MAX?INT_MAX:str_bytes(x.s)),str_ptr(x.s));
}
#endif
