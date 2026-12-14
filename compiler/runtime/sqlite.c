
/* Optional std.sqlite, for native applications only. The database owns
   prepared statements; handles are checked IDs, never host pointers.
   SQLite's stable C signatures: https://sqlite.org/capi3ref.html */
#ifdef _WIN32
typedef HMODULE SqlModule;
#define TH_SQL_FIND GetProcAddress
static SqlModule th_sql_load(void) {
    return LoadLibraryExW(L"winsqlite3.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);
}
#else
#include <dlfcn.h>
typedef void *SqlModule;
#define TH_SQL_FIND dlsym
static SqlModule th_sql_load(void) {
#ifdef __APPLE__
    return dlopen("/usr/lib/libsqlite3.dylib",RTLD_LOCAL|RTLD_NOW);
#else
    return dlopen("libsqlite3.so.0",RTLD_LOCAL|RTLD_NOW);
#endif
}
#endif

#define TH_SQL_AVAILABLE 1
#include <stdatomic.h>
typedef struct sqlite3 sqlite3;
typedef struct sqlite3_stmt sqlite3_stmt;
typedef void (*ThSqlFree)(void *);
#define TH_SQL_API(F) \
    F(int,threadsafe,(void)) \
    F(int,open_v2,(const char *,sqlite3 **,int,const char *)) \
    F(int,close,(sqlite3 *)) \
    F(const char *,errmsg,(sqlite3 *)) \
    F(int,limit,(sqlite3 *,int,int)) \
    F(int,prepare_v2,(sqlite3 *,const char *,int,sqlite3_stmt **,const char **)) \
    F(int,bind_parameter_count,(sqlite3_stmt *)) \
    F(int,bind_text,(sqlite3_stmt *,int,const char *,int,ThSqlFree)) \
    F(int,bind_int64,(sqlite3_stmt *,int,long long)) \
    F(int,bind_null,(sqlite3_stmt *,int)) \
    F(int,step,(sqlite3_stmt *)) \
    F(int,column_count,(sqlite3_stmt *)) \
    F(int,column_type,(sqlite3_stmt *,int)) \
    F(long long,column_int64,(sqlite3_stmt *,int)) \
    F(const unsigned char *,column_text,(sqlite3_stmt *,int)) \
    F(int,column_bytes,(sqlite3_stmt *,int)) \
    F(int,reset,(sqlite3_stmt *)) \
    F(int,clear_bindings,(sqlite3_stmt *)) \
    F(int,finalize,(sqlite3_stmt *))
#define TH_SQL_DECL(ret,name,params) typedef ret (*ThSql_##name) params; static ThSql_##name sql_##name;
TH_SQL_API(TH_SQL_DECL)
#undef TH_SQL_DECL

static bool th_sql_ready(void) {
    static bool tried, ready;
    if (tried) return ready;
    tried=true;
    SqlModule module=th_sql_load();
    if (!module) return false;
    /* Keep the system module loaded for the life of the process. */
#define TH_SQL_BIND(ret,name,params) sql_##name=(ThSql_##name)TH_SQL_FIND(module,"sqlite3_" #name); if (!sql_##name) return false;
    TH_SQL_API(TH_SQL_BIND)
#undef TH_SQL_BIND
    ready=true;
    return true;
}
#undef TH_SQL_API
#undef TH_SQL_FIND

enum { TH_CONNECTIONS=8, TH_STATEMENTS=32, TH_VALUE_BYTES=1048576, TH_PARAMS=32,
       TH_READY=0, TH_ROW=100, TH_DONE=101, TH_ERROR=-1 };
typedef struct {
    int64_t id;
    sqlite3 *db;
} ThConnection;
typedef struct {
    int64_t id;
    sqlite3_stmt *stmt;
    sqlite3 *db;
    int state;
    unsigned count;
    uint64_t bound;
} ThStatement;
/* Calls normally happen on the owner. A private request scope may
   also use SQLite after the owner loads and checks the system library.
   Tables and scratch never cross threads. A copied numeric ID can never
   alias an unrelated handle even when the same worker is reused. */
static _Thread_local ThConnection th_connections[TH_CONNECTIONS];
static _Thread_local ThStatement th_statements[TH_STATEMENTS];
static _Atomic int64_t th_sql_serial;
static int64_t th_sql_next(void) {
    int64_t id=atomic_load(&th_sql_serial);
    while (id<INT64_MAX) {
        if (atomic_compare_exchange_weak(&th_sql_serial,&id,id+1)) return id+1;
    }
    return 0;
}

static sqlite3 *th_connection(int64_t id) {
    for (size_t i=0;i<TH_CONNECTIONS;i++)
        if (th_connections[i].id==id) return th_connections[i].db;
    return NULL;
}

static ThStatement *th_statement(int64_t id) {
    for (size_t i=0;i<TH_STATEMENTS;i++)
        if (th_statements[i].stmt && th_statements[i].id==id) return &th_statements[i];
    return NULL;
}

static ThornResult th_sql_ok(const char *text) {
    return (ThornResult){true,text,strlen(text),NULL};
}

static ThornResult th_sql_id(int64_t id) {
    static _Thread_local char token[32];
    snprintf(token,sizeof token,"%lld",(long long)id);
    return th_sql_ok(token);
}

static ThornResult th_sql_error(sqlite3 *db,int code) {
    static _Thread_local char text[512];
    int n=snprintf(text,sizeof text,"SQLite (%d): %s",code,db ? sql_errmsg(db) : "cannot allocate database");
    if (n<0) return problem("SQLite error");
    if ((size_t)n>=sizeof text) {
        /* Preserve the SQLite diagnostic when a long identifier crosses
           the byte limit. A split UTF-8 scalar would fail the ABI check. */
        size_t cut=sizeof text-sizeof "...";
        while (cut && ((unsigned char)text[cut]&0xc0)==0x80) --cut;
        memcpy(text+cut,"...",sizeof "...");
    }
    return problem(text);
}

ThornResult th_host_sql_open(ThornView path,bool create) {
    if (!path.len || path.len>4095 || memchr(path.data,0,path.len) ||
            (path.len>=5 && !memcmp(path.data,"file:",5))) return problem("expected a plain database path");
    if (!th_sql_ready()) return problem("SQLite 3 system library unavailable");
    for (size_t i=0;i<TH_CONNECTIONS;i++) {
        if (th_connections[i].db) continue;
        char name[4096];
        memcpy(name,path.data,path.len);
        name[path.len]=0;
        sqlite3 *db=NULL;
        int rc=sql_open_v2(name,&db,2|(create?4:0),NULL); /* READWRITE | optional CREATE */
        if (rc) {
            ThornResult error=th_sql_error(db,rc);
            if (db) sql_close(db);
            return error;
        }
        sql_limit(db,0,TH_VALUE_BYTES); /* SQLITE_LIMIT_LENGTH */
        sql_limit(db,1,65536);          /* SQLITE_LIMIT_SQL_LENGTH */
        sql_limit(db,9,TH_PARAMS);      /* SQLITE_LIMIT_VARIABLE_NUMBER */
        int64_t token=th_sql_next();
        if (!token) { sql_close(db); break; }
        th_connections[i]=(ThConnection){token,db};
        return th_sql_id(token);
    }
    return problem("SQLite connection limit reached");
}

ThornResult th_host_sql_close(int64_t id) {
    for (size_t i=0;i<TH_CONNECTIONS;i++) {
        ThConnection *c=&th_connections[i];
        if (!c->db || c->id!=id) continue;
        /* sqlite3_close refuses live statements and rolls back an
           unfinished transaction when the connection actually closes. */
        int rc=sql_close(c->db);
        if (rc) return th_sql_error(c->db,rc);
        *c=(ThConnection){0};
        return th_sql_ok("");
    }
    return problem("closed SQLite connection");
}

ThornResult th_host_sql_prepare(int64_t id,ThornView text) {
    sqlite3 *db=th_connection(id);
    if (!db) return problem("closed SQLite connection");
    if (!text.len || text.len>65536 || memchr(text.data,0,text.len)) return problem("invalid SQL text");
    for (size_t i=0;i<TH_STATEMENTS;i++) {
        ThStatement *s=&th_statements[i];
        if (s->stmt) continue;
        const char *tail=NULL;
        sqlite3_stmt *stmt=NULL;
        int rc=sql_prepare_v2(db,text.data,(int)text.len,&stmt,&tail);
        if (rc) return th_sql_error(db,rc);
        if (!stmt) return problem("empty SQL statement");
        const char *end=text.data+text.len;
        while (tail<end && (*tail==' '||*tail=='\r'||*tail=='\n'||*tail=='\t')) ++tail;
        int count=sql_bind_parameter_count(stmt);
        if (tail!=end || count<0 || count>TH_PARAMS) {
            sql_finalize(stmt);
            return problem("expected one SQL statement with at most 32 parameters");
        }
        int64_t token=th_sql_next();
        if (!token) { sql_finalize(stmt); break; }
        *s=(ThStatement){token,stmt,db,TH_READY,(unsigned)count,0};
        return th_sql_id(token);
    }
    return problem("SQLite statement limit reached");
}

ThornResult th_host_sql_bind(int64_t id,int64_t index,int64_t kind,int64_t number,ThornView text) {
    ThStatement *s=th_statement(id);
    if (!s || s->state!=TH_READY || index<1 || index>s->count)
        return problem("invalid SQLite parameter or statement state");
    int i=(int)index, rc;
    uint64_t mask=UINT64_C(1)<<(i-1);
    s->bound &= ~mask;
    if (kind==1) rc=sql_bind_int64(s->stmt,i,(long long)number);
    else if (kind==3) {
        if (text.len>TH_VALUE_BYTES || (text.len && memchr(text.data,0,text.len)))
            return problem("invalid SQLite text parameter (embedded NUL or over 1 MiB)");
        /* SQLITE_TRANSIENT: SQLite must copy borrowed bytes before returning. */
        rc=sql_bind_text(s->stmt,i,text.len ? text.data : "",(int)text.len,(ThSqlFree)-1);
    } else if (kind==5) rc=sql_bind_null(s->stmt,i);
    else return problem("unsupported SQLite parameter type");
    if (rc) return th_sql_error(s->db,rc);
    s->bound |= mask;
    return th_sql_ok("");
}

ThornResult th_host_sql_step(int64_t id) {
    ThStatement *s=th_statement(id);
    if (!s || (s->state!=TH_READY && s->state!=TH_ROW)) return problem("closed or completed SQLite statement");
    if (s->bound!=(UINT64_C(1)<<s->count)-1) return problem("not all SQLite parameters were bound");
    int rc=sql_step(s->stmt);
    if (rc==TH_DONE || rc==TH_ROW) {
        s->state=rc;
        return th_sql_ok(rc==TH_ROW ? "row" : "done");
    }
    s->state=TH_ERROR;
    return th_sql_error(s->db,rc);
}

int64_t th_host_sql_type(int64_t id,int64_t col) {
    ThStatement *s=th_statement(id);
    if (!s || s->state!=TH_ROW || col<0 || col>=sql_column_count(s->stmt)) return -1;
    return sql_column_type(s->stmt,(int)col);
}

ThornResult th_host_sql_column(int64_t id,int64_t col) {
    int64_t kind=th_host_sql_type(id,col);
    if (kind==5) return problem("SQLite column is NULL");
    if (kind!=1 && kind!=3) return problem("expected a current SQLite INTEGER or TEXT column");
    ThStatement *s=th_statement(id);
    if (kind==1) {
        /* Do not convert a column in place and then rely on column_type. */
        static _Thread_local char number[32];
        snprintf(number,sizeof number,"%lld",sql_column_int64(s->stmt,(int)col));
        return th_sql_ok(number);
    }
    const unsigned char *data=sql_column_text(s->stmt,(int)col);
    if (!data) return problem("cannot convert SQLite column");
    int n=sql_column_bytes(s->stmt,(int)col);
    if (n<0 || n>TH_VALUE_BYTES || memchr(data,0,(size_t)n)) return problem("invalid SQLite column length or NUL");
    /* Copied and UTF-8 validated before the next SQLite call. */
    return (ThornResult){true,(const char *)data,(size_t)n,NULL};
}

ThornResult th_host_sql_reset(int64_t id) {
    ThStatement *s=th_statement(id);
    if (!s) return problem("closed SQLite statement");
    int rc=sql_reset(s->stmt);
    int cleared=sql_clear_bindings(s->stmt);
    s->state=cleared ? TH_ERROR : TH_READY;
    s->bound=0;
    return rc || cleared ? th_sql_error(s->db,rc ? rc : cleared) : th_sql_ok("");
}

ThornResult th_host_sql_finish(int64_t id) {
    ThStatement *s=th_statement(id);
    if (!s) return problem("closed SQLite statement");
    sqlite3 *db=s->db;
    int rc=sql_finalize(s->stmt);
    *s=(ThStatement){0};
    return rc ? th_sql_error(db,rc) : th_sql_ok("");
}

#ifdef THORN_TASKS
/* Fail the request rather than silently leak resources into the next
   request. Closing after finalize also rolls back a pending transaction. */
static bool th_sql_request_clean(void) {
    bool clean=true;
    for (size_t i=0;i<TH_STATEMENTS;i++) {
        ThStatement *s=&th_statements[i];
        if (!s->stmt) continue;
        sql_finalize(s->stmt);
        *s=(ThStatement){0};
        clean=false;
    }
    for (size_t i=0;i<TH_CONNECTIONS;i++) {
        ThConnection *c=&th_connections[i];
        if (!c->db) continue;
        if (sql_close(c->db)) abort(); /* all statements were finalized */
        *c=(ThConnection){0};
        clean=false;
    }
    return clean;
}
#endif
