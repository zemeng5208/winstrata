// Test-only, on an isolated GitHub runner. No trace file. Only aggregate counters for the fixture.
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <evntrace.h>
#include <evntcons.h>
#include <evntprov.h>
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstring>
#include <cwctype>
#include <iostream>
#include <map>
#include <string>
#include <thread>
#include <tuple>
#include <unordered_map>
#include <vector>
using namespace std;
static const GUID provider={0xedd08927,0x9cc4,0x4e65,{0xb9,0x70,0xc2,0x56,0x0f,0xb5,0xc2,0x89}};
using Tick = long long;
static Tick now_tick(){LARGE_INTEGER t;QueryPerformanceCounter(&t);return t.QuadPart;}
static const wchar_t* probe=L"ws-file-meter.exe";
struct Sum {uint64_t ops=0,bytes=0;};
struct Item {Tick when; DWORD pid; string bucket; DWORD size; DWORD flags, extra; uint64_t offset;};
static bool contains(const wstring& path,const wchar_t* n){return path.find(n)!=wstring::npos;}
static string classify(wstring path){
    transform(path.begin(),path.end(),path.begin(),[](wchar_t c){return wchar_t(towlower(c));});
    if(contains(path,L"ws-meter-check-"))return "selftest";
    if(contains(path,L"\\device\\namedpipe")||contains(path,L"\\device\\mailslot")||contains(path,L"\\device\\afd"))return "ipc";
    if(contains(path,L"\\winstrata-official-gui-")){
        if(contains(path,L"\\cache_data\\"))return "browser-cache";
        if(contains(path,L"gpucache")||contains(path,L"shadercache"))return "browser-gpu";
        if(contains(path,L"\\leveldb\\")||contains(path,L".sqlite")||contains(path,L"\\session storage\\"))return "browser-db";
        if(contains(path,L"\\preferences")||contains(path,L"\\local state"))return "browser-prefs";
        return "browser-other";
    }
    if(contains(path,L"\\winstrata-fullgui-093-")){
        if(contains(path,L"\\journal.wsj"))return "journal";
        if(contains(path,L"\\metrics\\"))return "metrics";
        if(contains(path,L"\\indexes\\"))return "indexes";
        if(contains(path,L"\\events\\"))return "events";
        if(contains(path,L"\\samples")||contains(path,L"\\.samples"))return "samples";
        if(contains(path,L"peaks.json"))return "peaks";
        if(contains(path,L"inventory"))return "inventory";
        if(contains(path,L"manifest.json"))return "manifest";
        if(contains(path,L"state.json"))return "state";
        if(contains(path,L".log")||contains(path,L".jsonl"))return "logs";
        if(contains(path,L"\\plugins\\"))return "plugins-other";
        return "workspace-other";
    }
    if(contains(path,L"\\device\\harddiskvolume")||contains(path,L"\\??\\"))return "disk-other";
    return "other";
}
static unsigned long long value(const EVENT_RECORD& r,size_t o,unsigned sz){
    unsigned long long x=0;
    if(sz>8||o+sz>r.UserDataLength)return 0;
    memcpy(&x,static_cast<const BYTE*>(r.UserData)+o,sz);return x;
}
struct Meter {
    struct {EVENT_TRACE_PROPERTIES prop; wchar_t name[256];} conf{};
    wstring name;
    TRACEHANDLE session=0,handle=INVALID_PROCESSTRACE_HANDLE;
    thread consumer;
    unordered_map<uint64_t,string> opened;
    vector<Item> items;
    uint64_t overflow=0,malformed=0,opens=0,writes=0;
    ULONG result=0;
    void track(const EVENT_RECORD& r){
        const auto &h=r.EventHeader;
        if(!IsEqualGUID(h.ProviderId,provider))return;
        const unsigned id=h.EventDescriptor.Id, v=h.EventDescriptor.Version;
        if(id!=12&&id!=13&&id!=14&&id!=16)return;
        if(v>1){malformed++;return;}
        const unsigned p=(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER)?4:8;
        const unsigned obj=(v?1:2)*p+(id==16?8:0);const uint64_t key=value(r,obj,p);
        if(!key){malformed++;return;}
        if(id==13||id==14){opened.erase(key);return;}
        if(id==12){
            ++opens;
            const unsigned off=obj+p+(v?4:0)+12;
            if(off+2>r.UserDataLength||(r.UserDataLength-off)%2){++malformed;return;}
            if(opened.size()>=32768){++overflow;return;}
            const auto ptr=reinterpret_cast<const wchar_t*>(static_cast<const BYTE*>(r.UserData)+off);
            opened[key]=classify(wstring(ptr,(r.UserDataLength-off)/sizeof(wchar_t)));
            return;
        }
        const unsigned pos=obj+2*p+(v?4:0);
        if(pos+4>r.UserDataLength){++malformed;return;}
        ++writes;
        if(items.size()>=150000){++overflow;return;}
        auto it=opened.find(key);
        items.push_back({h.TimeStamp.QuadPart,h.ProcessId,it==opened.end()?"unknown":it->second,static_cast<DWORD>(value(r,pos,4)),static_cast<DWORD>(value(r,pos+4,4)),v?static_cast<DWORD>(value(r,pos+8,4)):0,value(r,0,8)});
    }
    static void WINAPI receive(EVENT_RECORD* r){
        static_cast<Meter*>(r->UserContext)->track(*r);
    }
    bool start(int index,wstring names){
        name=L"WinStrata-file-meter-"+to_wstring(GetCurrentProcessId())+L"-"+to_wstring(index);
        auto& t=conf.prop;
        t.Wnode.BufferSize=sizeof(conf);t.Wnode.Flags=WNODE_FLAG_TRACED_GUID;t.Wnode.ClientContext=1;
        t.LogFileMode=EVENT_TRACE_REAL_TIME_MODE|EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING;
        t.BufferSize=64;t.MinimumBuffers=8;t.MaximumBuffers=64;t.FlushTimer=1;
        t.LoggerNameOffset=sizeof(EVENT_TRACE_PROPERTIES);
        ULONG rc=StartTraceW(&session,name.c_str(),&t);
        if(rc){cerr<<"meter start "<<rc<<endl;session=0;return false;}
        EVENT_TRACE_LOGFILEW cfg={};cfg.LoggerName=name.data();cfg.Context=this;
        cfg.ProcessTraceMode=PROCESS_TRACE_MODE_REAL_TIME|PROCESS_TRACE_MODE_EVENT_RECORD|PROCESS_TRACE_MODE_RAW_TIMESTAMP;
        cfg.EventRecordCallback=receive;handle=OpenTraceW(&cfg);
        if(handle==INVALID_PROCESSTRACE_HANDLE){cerr<<"meter open "<<GetLastError()<<endl;return false;}
        consumer=thread([this](){result=ProcessTrace(&handle,1,nullptr,nullptr);});
        names=wstring(probe)+L";"+names;
        if(names.size()>=512)return false;
        struct {BOOLEAN in;UCHAR reserved;USHORT count;USHORT ids[4];} ids={TRUE,0,4,{12,13,14,16}};
        EVENT_FILTER_DESCRIPTOR filters[2]={{reinterpret_cast<ULONGLONG>(names.c_str()),static_cast<ULONG>((names.size()+1)*2),EVENT_FILTER_TYPE_EXECUTABLE_NAME},
            {reinterpret_cast<ULONGLONG>(&ids),sizeof(ids),EVENT_FILTER_TYPE_EVENT_ID}};
        ENABLE_TRACE_PARAMETERS opts={};opts.Version=ENABLE_TRACE_PARAMETERS_VERSION_2;
        opts.EnableFilterDesc=filters;opts.FilterDescCount=2;
        rc=EnableTraceEx2(session,&provider,EVENT_CONTROL_CODE_ENABLE_PROVIDER,TRACE_LEVEL_VERBOSE,0x2a0,0,10000,&opts);
        if(rc){cerr<<"meter enable "<<rc<<endl;return false;}
        return true;
    }
    bool stop(){
        if(!session)return true;
        auto& t=conf.prop;
        ULONG rc=ControlTraceW(session,nullptr,&t,EVENT_TRACE_CONTROL_STOP);
        if(rc&&handle!=INVALID_PROCESSTRACE_HANDLE)CloseTrace(handle);
        if(consumer.joinable())consumer.join();
        if(!rc&&handle!=INVALID_PROCESSTRACE_HANDLE)CloseTrace(handle);
        session=0;handle=INVALID_PROCESSTRACE_HANDLE;
        cout<<"WS_EVENTS opens="<<opens<<" writes="<<writes<<" lost="<<t.EventsLost<<" buffers="<<t.RealTimeBuffersLost
            <<" malformed="<<malformed<<" overflow="<<overflow<<" rc="<<rc<<" consumer="<<result<<endl;
        return !rc&&!result&&!overflow&&!malformed&&!t.EventsLost&&!t.RealTimeBuffersLost;
    }
    ~Meter(){stop();}
};
static bool calibrate(){
    wchar_t base[MAX_PATH]={};if(!GetTempPathW(MAX_PATH,base))return false;
    auto path=wstring(base)+L"ws-meter-check-"+to_wstring(GetCurrentProcessId())+L".tmp";
    HANDLE f=CreateFileW(path.c_str(),GENERIC_READ|GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_TEMPORARY|FILE_FLAG_DELETE_ON_CLOSE,nullptr);
    if(f==INVALID_HANDLE_VALUE)return false;
    array<unsigned char,4096> bytes={};bool ok=true;
    for(DWORD i=0;i<18;i++){
        bytes[0]=static_cast<unsigned char>(i);
        DWORD n=0,want=i==17?123:4096;
        if(SetFilePointer(f,0,nullptr,FILE_BEGIN)!=0||!WriteFile(f,bytes.data(),want,&n,nullptr)||n!=want)ok=false;
    }
    LARGE_INTEGER size{};bool same=GetFileSizeEx(f,&size)&&size.QuadPart==4096;
    CloseHandle(f);
    return same&&ok;
}
int main(int argc,char** argv){
    const bool interactive=argc==2&&string(argv[1])=="fixture";
    Meter meters[2];
    if(!meters[0].start(0,L"pr093-fullgui-release-runner.exe;msedgewebview2.exe;winstrata-strata-apps.exe;winstrata-strata-budget.exe;winstrata-strata-dependency.exe;winstrata-strata-disk.exe;winstrata-strata-filter.exe;winstrata-strata-health.exe;winstrata-strata-mcp.exe;winstrata-strata-net.exe;winstrata-strata-process.exe;winstrata-strata-pulse.exe")||
       !meters[1].start(1,L"winstrata-strata-rescue.exe;winstrata-strata-rules.exe;winstrata-strata-script.exe;winstrata-strata-security.exe;winstrata-strata-services.exe;winstrata-strata-snapshot.exe;winstrata-strata-startup.exe;winstrata-strata-storage.exe;winstrata-strata-tag.exe;winstrata-strata-timeline.exe;winstrata-strata-trust.exe;winstrata-strata-update.exe"))return 2;
    Sleep(150);
    if(!calibrate()){cerr<<"could not calibrate"<<endl;return 3;}
    Tick opened=now_tick(),live=0,finish=0;
    if(interactive){
        cout<<"READY"<<endl;string cmd;
        if(!getline(cin,cmd)||cmd!="observe")return 4;live=now_tick();cout<<"OBSERVING"<<endl;
        if(!getline(cin,cmd)||cmd!="exit")return 4;finish=now_tick();cout<<"DRAINING"<<endl;
        if(!getline(cin,cmd)||cmd!="done")return 4;
    }
    Sleep(500);
    bool ok=true;
    for(auto& m:meters){
        if(!m.stop())ok=false;
        Sum test;map<tuple<string,DWORD,DWORD,DWORD,uint64_t>,size_t> observed;
        map<tuple<int,DWORD,string>,Sum> grouped;
        for(const auto& i:m.items){
            if(i.pid==GetCurrentProcessId()&&!interactive) observed[{i.bucket,i.size,i.flags,i.extra,i.offset}]++;
            if(i.pid==GetCurrentProcessId()&&i.bucket=="selftest"){
                test.bytes+=i.size;test.ops++;continue;
            }
            if(!interactive||i.when<opened)continue;
            int part=i.when<live?0:i.when<finish?1:2;
            auto& row=grouped[make_tuple(part,i.pid,i.bucket)];row.ops++;row.bytes+=i.size;
        }
        for(auto& [k,n]:observed){auto [c,b,f,e,o]=k;cout<<"WS_OBSERVED group="<<c<<" count="<<n<<" size="<<b<<" flags="<<f<<" extra="<<e<<" offset="<<o<<endl;}
        cout<<"WS_CONTROL calls="<<test.ops<<" bytes="<<test.bytes<<" size=4096"<<endl;
        if(test.ops!=18||test.bytes!=17*4096+123)ok=false;
        for(auto& [key,row]:grouped){
            auto [part,pid,cat]=key;
            cout<<"WS_FILEIO "<<part<<" "<<pid<<" "<<cat<<" "<<row.ops<<" "<<row.bytes<<"\n";
        }
    }
    return ok?0:5;
}
