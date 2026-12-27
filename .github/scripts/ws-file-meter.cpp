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
#include <sstream>
#include <string>
#include <thread>
#include <tuple>
#include <unordered_map>
#include <vector>
using namespace std;
static const GUID provider={0xedd08927,0x9cc4,0x4e65,{0xb9,0x70,0xc2,0x56,0x0f,0xb5,0xc2,0x89}};
using Tick = long long;
static Tick now_tick(){LARGE_INTEGER t;QueryPerformanceCounter(&t);return t.QuadPart;}
struct Sum {uint64_t ops=0,bytes=0;};
struct Item {Tick when; DWORD pid; string bucket; DWORD size, flags; bool read;};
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
        if(contains(path,L"\\browsermetrics"))return "browser-metrics";
        if(contains(path,L"\\crashpad\\"))return "browser-crashpad";
        if(contains(path,L"\\network\\"))return "browser-network";
        if(contains(path,L"\\local storage\\")||contains(path,L"\\indexeddb\\"))return "browser-storage";
        if(contains(path,L"\\code cache\\")||contains(path,L"\\cache\\"))return "browser-code";
        if(contains(path,L"\\shared dictionary\\"))return "browser-dictionary";
        if(contains(path,L"\\history"))return "browser-history";
        if(contains(path,L"\\login data")||contains(path,L"\\web data"))return "browser-sql-data";
        if(contains(path,L"\\favicon")||contains(path,L"\\visited links"))return "browser-assets";
        if(contains(path,L"\\sessions\\"))return "browser-session";
        if(contains(path,L"\\shared_proto_db\\")||contains(path,L"\\site characteristics database\\"))return "browser-site-db";
        if(contains(path,L"\\first_party_sets.db"))return "browser-first-party";
        if(contains(path,L"\\heavy_ad_intervention"))return "browser-intervention";
        if(contains(path,L"\\dips"))return "browser-dips";
        if(contains(path,L"\\sharedstorage"))return "browser-shared";
        if(contains(path,L"\\edgehubappusage")||contains(path,L"\\edgeedrop"))return "browser-edge-sql";
        if(contains(path,L"\\webassist")||contains(path,L"\\extensionactivity"))return "browser-edge-tables";
        if(contains(path,L"-journal"))return "browser-journal";
        if(contains(path,L"-wal"))return "browser-wal";
        if(contains(path,L".db"))return "browser-database";
        if(contains(path,L"\\service worker\\"))return "browser-workers";
        if(contains(path,L"\\dawn")||contains(path,L"\\grshadercache")||contains(path,L"\\graphite"))return "browser-gpu";
        if(contains(path,L"\\extension")||contains(path,L"\\edge"))return "browser-edge";
        if(contains(path,L"\\safe browsing"))return "browser-safety";
        if(contains(path,L".log"))return "browser-log";
        if(contains(path,L".tmp")||contains(path,L"\\~"))return "browser-temp";
        if(contains(path,L"\\default\\"))return "browser-default";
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
        if(contains(path,L"\\strata.net\\"))return "plugins-net";
        if(contains(path,L"\\strata.pulse\\"))return "plugins-pulse";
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
    unordered_map<uint64_t,string> opened, fileNames;
    vector<Item> items;
    DWORD host=0;
    map<tuple<Tick,string,bool>,Sum> readGroups;
    Tick zero=now_tick(),ticks=0;
    uint64_t selfRead=0;
    unordered_map<uint64_t,Item> pending;
    uint64_t attempts=0,declined=0,dropped=0;
    uint64_t overflow=0,malformed=0,opens=0,writes=0;
    ULONG result=0;
    void track(const EVENT_RECORD& r){
        const auto &h=r.EventHeader;
        if(!IsEqualGUID(h.ProviderId,provider))return;
        const unsigned id=h.EventDescriptor.Id, v=h.EventDescriptor.Version;
        if(id==24){
            if(h.EventDescriptor.Version!=0||(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER)||r.UserDataLength<20){++malformed;return;}
            auto it=pending.find(value(r,0,8));
            if(it==pending.end())return;
            auto status=value(r,16,4);
            auto done=value(r,8,8);
            if(status==0 && done<=it->second.size) {
                it->second.size=static_cast<DWORD>(done);
                if(it->second.read){
                    auto& i=it->second;
                    if(i.pid==GetCurrentProcessId()&&i.bucket=="selftest")selfRead+=done;
                    else if(i.pid==host){
                        auto &slot=readGroups[make_tuple((i.when-zero)/(ticks*15),i.bucket,(i.flags&2)!=0)];
                        slot.ops++;slot.bytes+=done;
                    }
                } else if(items.size()<150000)items.push_back(it->second);
                else ++overflow;
            } else if(it->second.read&&status!=0){ } else if(status==0xc01c0004ULL&&done==0)++declined;
            else if(status==0||done) ++malformed;
            else ++dropped;
            pending.erase(it);return;
        }
        if(id==10||id==11){
            const unsigned width=(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER)?4:8;
            if(v!=0||r.UserDataLength<width+2||(r.UserDataLength-width)%2){++malformed;return;}
            auto fileKey=value(r,0,width);
            if(id==11){fileNames.erase(fileKey);return;}
            if(fileNames.size()>=65536){++overflow;return;}
            const auto ptr=reinterpret_cast<const wchar_t*>(static_cast<const BYTE*>(r.UserData)+width);
            if(fileKey)fileNames[fileKey]=classify(wstring(ptr,(r.UserDataLength-width)/sizeof(wchar_t)));
            return;
        }
        if(id!=12&&id!=13&&id!=14&&id!=15&&id!=16)return;
        if(id==15&&h.ProcessId!=host&&h.ProcessId!=GetCurrentProcessId())return;
        if(v>1){malformed++;return;}
        const unsigned p=(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER)?4:8;
        const unsigned obj=(v?1:2)*p+(id>=15?8:0);const uint64_t key=value(r,obj,p);
        if(!key){malformed++;return;}
        if(id==13)return;
        if(id==14){opened.erase(key);return;}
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
        if(pos+8>r.UserDataLength){++malformed;return;}
        if(id==16)++writes;
        if(pending.size()>=16384){++overflow;return;}
        auto it=opened.find(key);
        auto named=fileNames.find(value(r,obj+p,p));
        string bucket=it==opened.end()?"unknown":it->second;
        if(named!=fileNames.end()){
            if(bucket=="unknown")bucket=named->second;
            else if(bucket!=named->second)bucket="ambiguous";
        }
        auto irp=value(r,8,p);
        if(!irp||pending.count(irp))++malformed;
        auto amount=static_cast<DWORD>(value(r,pos,4));
        if(id==16)attempts+=amount;
        pending[irp]={h.TimeStamp.QuadPart,h.ProcessId,bucket,amount,static_cast<DWORD>(value(r,pos+4,4)),id==15};
    }
    static void WINAPI receive(EVENT_RECORD* r){
        static_cast<Meter*>(r->UserContext)->track(*r);
    }
    bool start(int index){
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
        struct {BOOLEAN in;UCHAR reserved;USHORT count;USHORT ids[8];} ids={TRUE,0,8,{10,11,12,13,14,15,16,24}};
        EVENT_FILTER_DESCRIPTOR filter={reinterpret_cast<ULONGLONG>(&ids),sizeof(ids),EVENT_FILTER_TYPE_EVENT_ID};
        ENABLE_TRACE_PARAMETERS opts={};opts.Version=ENABLE_TRACE_PARAMETERS_VERSION_2;
        opts.EnableFilterDesc=&filter;opts.FilterDescCount=1;
        rc=EnableTraceEx2(session,&provider,EVENT_CONTROL_CODE_ENABLE_PROVIDER,TRACE_LEVEL_VERBOSE,0x3f0,0,10000,&opts);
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
            <<" malformed="<<malformed<<" requested="<<attempts<<" completed_ops="<<items.size()<<" fast_io_declined="<<declined<<" other_unsuccessful="<<dropped<<" unpaired="<<pending.size()<<" overflow="<<overflow<<" rc="<<rc<<" consumer="<<result<<endl;
        return !rc&&!result&&!overflow&&!malformed&&pending.empty()&&!t.EventsLost&&!t.RealTimeBuffersLost;
    }
    ~Meter(){stop();}
};
static bool calibrate(){
    wchar_t base[MAX_PATH]={};if(!GetTempPathW(MAX_PATH,base))return false;
    auto path=wstring(base)+L"ws-meter-check-"+to_wstring(GetCurrentProcessId())+L".tmp";
    HANDLE f=CreateFileW(path.c_str(),GENERIC_READ|GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_TEMPORARY|FILE_FLAG_DELETE_ON_CLOSE,nullptr);
    if(f==INVALID_HANDLE_VALUE)return false;
    array<unsigned char,4096> bytes={};bool ok=true;
    IO_COUNTERS c0{},c1{};
    GetProcessIoCounters(GetCurrentProcess(),&c0);
    for(DWORD i=0;i<18;i++){
        bytes[0]=static_cast<unsigned char>(i);
        DWORD n=0,want=i==17?123:4096;
        if(SetFilePointer(f,0,nullptr,FILE_BEGIN)!=0||!WriteFile(f,bytes.data(),want,&n,nullptr)||n!=want)ok=false;
    }
    GetProcessIoCounters(GetCurrentProcess(),&c1);
    cerr<<"WS_COMPARE ops="<<c1.WriteOperationCount-c0.WriteOperationCount<<" bytes="<<c1.WriteTransferCount-c0.WriteTransferCount<<endl;
    ok=ok&&c1.WriteOperationCount-c0.WriteOperationCount==18&&c1.WriteTransferCount-c0.WriteTransferCount==69755;
    LARGE_INTEGER size{};bool same=GetFileSizeEx(f,&size)&&size.QuadPart==4096;
    DWORD got=0;
    if(SetFilePointer(f,0,nullptr,FILE_BEGIN)!=0||!ReadFile(f,bytes.data(),4096,&got,nullptr)||got!=4096||bytes[0]!=17)ok=false;
    CloseHandle(f);
    return same&&ok;
}
int main(int argc,char** argv){
    const bool interactive=argc==3&&string(argv[1])=="fixture";
    Meter meters[1];
    LARGE_INTEGER frequency{};
    if(!QueryPerformanceFrequency(&frequency))return 2;
    meters[0].ticks=frequency.QuadPart;
    if(interactive)meters[0].host=static_cast<DWORD>(stoul(argv[2]));
    if(!meters[0].start(0))return 2;
    Sleep(150);
    if(!calibrate()){cerr<<"could not calibrate"<<endl;return 3;}
    Tick opened=now_tick(),live=0,finish=0;
    if(interactive){
        cout<<"READY"<<endl;string cmd;
        if(!getline(cin,cmd)||cmd!="observe")return 4;live=now_tick();cout<<"OBSERVING"<<endl;
        if(!getline(cin,cmd))return 4;
        istringstream timing(cmd);string tag;
        if(!(timing>>tag>>live>>finish)||tag!="exit"||live<=opened||finish<=live||finish>now_tick())return 4;
        cout<<"DRAINING"<<endl;
        if(!getline(cin,cmd)||cmd!="done")return 4;
    }
    Sleep(500);
    bool ok=true;
    for(auto& m:meters){
        if(!m.stop())ok=false;
        cout<<"WS_READ_CONTROL "<<m.selfRead<<" "<<(live-m.zero)/m.ticks<<endl;
        if(m.selfRead!=4096)ok=false;
        for(const auto& [key,row]:m.readGroups){
            const auto& [period,cat,paging]=key;
            cout<<"WS_READ "<<period<<" "<<cat<<" "<<paging<<" "<<row.ops<<" "<<row.bytes<<"\n";
        }
        Sum test;
        map<tuple<int,DWORD,string,DWORD>,Sum> grouped;
        map<tuple<Tick,string,bool,DWORD>,Sum> bins;
        LARGE_INTEGER freq{};
        if(!QueryPerformanceFrequency(&freq))return 6;
        for(const auto& i:m.items){
            if(i.pid==GetCurrentProcessId()&&i.bucket=="selftest"){
                test.bytes+=i.size;test.ops++;continue;
            }
            if(!interactive||i.when<opened)continue;
            int part=i.when<live?0:i.when<finish?1:2;
            auto& row=grouped[make_tuple(part,i.pid,i.bucket,i.flags)];row.ops++;row.bytes+=i.size;
            if(part==1 && i.bucket!="unknown"&&i.bucket!="ambiguous"&&i.bucket!="other"&&i.bucket!="disk-other"&&i.bucket!="ipc"){
                auto& bin=bins[make_tuple((i.when-live)/(freq.QuadPart*30),i.bucket,i.pid==4,i.flags)];
                ++bin.ops;bin.bytes+=i.size;
            }
        }
        cout<<"WS_CONTROL calls="<<test.ops<<" bytes="<<test.bytes<<" size=4096"<<endl;
        if(test.ops!=18||test.bytes!=17*4096+123)ok=false;
        for(const auto& [key,row]:bins){
            const auto& [period,cat,system,flags]=key;
            cout<<"WS_BIN "<<period<<" "<<cat<<" "<<system<<" "<<row.ops<<" "<<row.bytes<<" "<<flags<<"\n";
        }
        for(auto& [key,row]:grouped){
            auto [part,pid,cat,flags]=key;
            cout<<"WS_FILEIO "<<part<<" "<<pid<<" "<<cat<<" "<<row.ops<<" "<<row.bytes<<" "<<flags<<"\n";
        }
    }
    return ok?0:5;
}
