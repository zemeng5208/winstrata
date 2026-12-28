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
struct Item {Tick when; DWORD pid; string bucket; DWORD size, flags; uint64_t offset=0; unsigned name=0;};
static bool contains(const wstring& path,const wchar_t* n){return path.find(n)!=wstring::npos;}
static string classify(wstring path){
    transform(path.begin(),path.end(),path.begin(),[](wchar_t c){return wchar_t(towlower(c));});
    if(contains(path,L"ws-meter-disk-"))return "disk-test";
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
    struct Disk {Tick when; DWORD device; DWORD size; string group;};
    vector<Disk> disk;
    size_t diskEvents=0;
    size_t diskInfo[9]={};
    unordered_map<uint64_t,string> knownKeys;
    map<wstring,unsigned> ids;
    unordered_map<uint64_t,unsigned> paths;
    unsigned pathId(const wstring& path,const string& bucket){
        if(bucket=="disk-other"||bucket=="other"||bucket=="unknown"||bucket=="ipc"||bucket=="ambiguous")return 0;
        if(ids.size()>32768){++overflow;return 0;}
        return ids.emplace(path,static_cast<unsigned>(ids.size()+1)).first->second;
    }
    unordered_map<uint64_t,Item> pending;
    uint64_t attempts=0,declined=0,dropped=0;
    uint64_t overflow=0,malformed=0,opens=0,writes=0;
    ULONG result=0;
    void track(const EVENT_RECORD& r){
        const auto &h=r.EventHeader;
        static const GUID diskIo={0x3d6fa8d4,0xfe05,0x11d0,{0x9d,0xda,0x00,0xc0,0x4f,0xd7,0xba,0x7c}};
        static const GUID fileIo={0x90cbdc39,0x4a3e,0x11d1,{0x84,0xf4,0x00,0x00,0xf8,0x04,0x64,0xe3}};
        if(IsEqualGUID(h.ProviderId,fileIo)){
            if(h.EventDescriptor.Opcode!=0&&h.EventDescriptor.Opcode!=32&&h.EventDescriptor.Opcode!=35)return;
            if(r.UserDataLength<10||r.UserDataLength%2||(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER))return;
            auto fk=value(r,0,8);
            auto ptr=reinterpret_cast<const wchar_t*>(static_cast<const BYTE*>(r.UserData)+8);
            if(fk&&knownKeys.size()<65536)knownKeys[fk]=classify(wstring(ptr,(r.UserDataLength-8)/2));
            return;
        }
        if(IsEqualGUID(h.ProviderId,diskIo)){
            if(h.EventDescriptor.Opcode!=11)return;
            ++diskEvents;
            if(r.UserDataLength<32||(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER)){++malformed;return;}
            auto file=value(r,24,8);
            auto irp=r.UserDataLength>=40?value(r,32,8):0;
            string tag="unmapped";
            auto merge=[&](const string& part,size_t idx){
                ++diskInfo[idx];
                if(part=="unknown"||part.empty())return;
                if(tag=="unmapped")tag=part;
                else if(tag!=part)tag="ambiguous";
            };
            if(file)++diskInfo[0];
            if(irp)++diskInfo[1];
            if(file&&fileNames.count(file))merge(fileNames.at(file),2);
            if(file&&knownKeys.count(file))merge(knownKeys.at(file),3);
            if(irp&&pending.count(irp))merge(pending.at(irp).bucket,4);
            if(file&&opened.count(file))merge(opened.at(file),5);
            if(tag=="disk-test")++diskInfo[6];
            if(disk.size()<250000)disk.push_back({h.TimeStamp.QuadPart,static_cast<DWORD>(value(r,0,4)),static_cast<DWORD>(value(r,8,4)),tag});
            else ++overflow;
            return;
        }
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
                if(items.size()<150000)items.push_back(it->second);
                else ++overflow;
            } else if(status==0xc01c0004ULL&&done==0)++declined;
            else if(status==0||done) ++malformed;
            else ++dropped;
            pending.erase(it);return;
        }
        if(id==10||id==11){
            const unsigned width=(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER)?4:8;
            if(v!=0||r.UserDataLength<width+2||(r.UserDataLength-width)%2){++malformed;return;}
            auto fileKey=value(r,0,width);
            if(id==11){knownKeys.erase(fileKey);fileNames.erase(fileKey);return;}
            if(fileNames.size()>=65536){++overflow;return;}
            const auto ptr=reinterpret_cast<const wchar_t*>(static_cast<const BYTE*>(r.UserData)+width);
            if(fileKey)fileNames[fileKey]=classify(wstring(ptr,(r.UserDataLength-width)/sizeof(wchar_t)));
            return;
        }
        if(id!=12&&id!=13&&id!=14&&id!=16)return;
        if(v>1){malformed++;return;}
        const unsigned p=(h.Flags&EVENT_HEADER_FLAG_32_BIT_HEADER)?4:8;
        const unsigned obj=(v?1:2)*p+(id==16?8:0);const uint64_t key=value(r,obj,p);
        if(!key){malformed++;return;}
        if(id==13)return;
        if(id==14){opened.erase(key);paths.erase(key);return;}
        if(id==12){
            ++opens;
            const unsigned off=obj+p+(v?4:0)+12;
            if(off+2>r.UserDataLength||(r.UserDataLength-off)%2){++malformed;return;}
            if(opened.size()>=32768){++overflow;return;}
            const auto ptr=reinterpret_cast<const wchar_t*>(static_cast<const BYTE*>(r.UserData)+off);
            wstring name(ptr,(r.UserDataLength-off)/sizeof(wchar_t));
            if(!name.empty()&&name.back()==0)name.pop_back();
            opened[key]=classify(name);
            if(unsigned index=pathId(name,opened[key]))paths[key]=index;
            else paths.erase(key);
            return;
        }
        const unsigned pos=obj+2*p+(v?4:0);
        if(pos+8>r.UserDataLength){++malformed;return;}
        ++writes;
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
        attempts+=amount;
        pending[irp]={h.TimeStamp.QuadPart,h.ProcessId,bucket,amount,static_cast<DWORD>(value(r,pos+4,4)),value(r,0,8),paths.count(key)?paths[key]:0};
    }
    static void WINAPI receive(EVENT_RECORD* r){
        static_cast<Meter*>(r->UserContext)->track(*r);
    }
    bool start(int index){
        name=L"WinStrata-file-meter-"+to_wstring(GetCurrentProcessId())+L"-"+to_wstring(index);
        auto& t=conf.prop;
        t.Wnode.BufferSize=sizeof(conf);t.Wnode.Flags=WNODE_FLAG_TRACED_GUID;t.Wnode.ClientContext=1;
        t.LogFileMode=EVENT_TRACE_REAL_TIME_MODE|EVENT_TRACE_SYSTEM_LOGGER_MODE;
        t.Wnode.Guid={0xc0038182,0x20c8,0x4cf9,{0x9a,0x8f,0x11,0x71,0x1b,0x18,0x8e,0x39}};
        t.EnableFlags=EVENT_TRACE_FLAG_DISK_IO|EVENT_TRACE_FLAG_DISK_FILE_IO;
        t.BufferSize=128;t.MinimumBuffers=16;t.MaximumBuffers=128;t.FlushTimer=1;
        t.LoggerNameOffset=sizeof(EVENT_TRACE_PROPERTIES);
        ULONG rc=StartTraceW(&session,name.c_str(),&t);
        if(rc){cerr<<"meter start "<<rc<<endl;session=0;return false;}
        EVENT_TRACE_LOGFILEW cfg={};cfg.LoggerName=name.data();cfg.Context=this;
        cfg.ProcessTraceMode=PROCESS_TRACE_MODE_REAL_TIME|PROCESS_TRACE_MODE_EVENT_RECORD|PROCESS_TRACE_MODE_RAW_TIMESTAMP;
        cfg.EventRecordCallback=receive;handle=OpenTraceW(&cfg);
        if(handle==INVALID_PROCESSTRACE_HANDLE){cerr<<"meter open "<<GetLastError()<<endl;return false;}
        consumer=thread([this](){result=ProcessTrace(&handle,1,nullptr,nullptr);});
        struct {BOOLEAN in;UCHAR reserved;USHORT count;USHORT ids[7];} ids={TRUE,0,7,{10,11,12,13,14,16,24}};
        EVENT_FILTER_DESCRIPTOR filter={reinterpret_cast<ULONGLONG>(&ids),sizeof(ids),EVENT_FILTER_TYPE_EVENT_ID};
        ENABLE_TRACE_PARAMETERS opts={};opts.Version=ENABLE_TRACE_PARAMETERS_VERSION_2;
        opts.EnableFilterDesc=&filter;opts.FilterDescCount=1;
        rc=EnableTraceEx2(session,&provider,EVENT_CONTROL_CODE_ENABLE_PROVIDER,TRACE_LEVEL_VERBOSE,0x2f0,0,10000,&opts);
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
    CloseHandle(f);
    return same&&ok;
}
int main(int argc,char** argv){
    const bool interactive=argc==2&&string(argv[1])=="fixture";
    Meter meters[1];
    if(!meters[0].start(0))return 2;
    Sleep(150);
    {
        wchar_t base[MAX_PATH]={};if(!GetTempPathW(MAX_PATH,base))return 3;
        auto path=wstring(base)+L"ws-meter-disk-"+to_wstring(GetCurrentProcessId())+L".tmp";
        HANDLE f=CreateFileW(path.c_str(),GENERIC_READ|GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL|FILE_FLAG_WRITE_THROUGH,nullptr);
        if(f==INVALID_HANDLE_VALUE)return 3;
        array<unsigned char,4096> bytes={};
        bool written=true;
        for(DWORD j=0;j<4;++j){
            bytes[0]=static_cast<unsigned char>(j+1);
            DWORD n=0;
            if(!WriteFile(f,bytes.data(),4096,&n,nullptr)||n!=4096||!FlushFileBuffers(f))written=false;
        }
        CloseHandle(f);
        if(!DeleteFileW(path.c_str())||!written)return 3;
    }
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
        Sum test;
        map<tuple<int,unsigned,string>,Sum> physical;
        map<tuple<int,DWORD,string>,Sum> rates;
        LARGE_INTEGER qpc{};if(!QueryPerformanceFrequency(&qpc))return 6;
        uint64_t known=0;
        for(const auto& i:m.disk){
            int part=i.when<opened?-1:i.when<live?0:i.when<finish?1:2;
            auto& z=physical[make_tuple(part,i.device,i.group)];
            z.ops++;z.bytes+=i.size;
            if(i.group=="disk-test")known+=i.size;
            if(part==1){
                auto& x=rates[make_tuple(int((i.when-live)/(qpc.QuadPart*60)),i.device,i.group)];
                x.ops++;x.bytes+=i.size;
            }
        }
        cout<<"WS_DISK_CONTROL "<<m.diskEvents<<" "<<known<<"\n";
        cout<<"WS_DISK_INFO";for(auto n:m.diskInfo)cout<<" "<<n;cout<<endl;
        if(known!=16384)ok=false;
        for(const auto& [key,z]:physical){
            const auto& [part,device,name]=key;
            cout<<"WS_DISKIO "<<part<<" "<<device<<" "<<name<<" "<<z.ops<<" "<<z.bytes<<"\n";
        }
        for(const auto& [key,z]:rates){
            const auto& [minute,device,label]=key;
            cout<<"WS_RATE "<<minute<<" "<<device<<" "<<label<<" "<<z.ops<<" "<<z.bytes<<"\n";
        }
        using Group=tuple<int,DWORD,string,bool>;
        struct Coverage{uint64_t received=0,unique=0,unmapped=0; map<unsigned,vector<pair<uint64_t,uint64_t>>> spans;};
        map<Group,Coverage> report;
        auto add=[&](int phase,const Item& item){
            auto& g=report[make_tuple(phase,item.pid,item.bucket,(item.flags&2)!=0)];
            g.received+=item.size;
            if(!item.name||item.offset>=(uint64_t(1)<<61))g.unmapped+=item.size;
            else g.spans[item.name].emplace_back(item.offset,item.offset+item.size);
        };
        map<tuple<int,DWORD,string,DWORD>,Sum> grouped;
        map<tuple<Tick,string,bool,DWORD>,Sum> bins;
        LARGE_INTEGER freq{};
        if(!QueryPerformanceFrequency(&freq))return 6;
        for(const auto& i:m.items){
            if(i.pid==GetCurrentProcessId()&&i.bucket=="selftest"){
                test.bytes+=i.size;test.ops++;add(-1,i);continue;
            }
            if(!interactive||i.when<opened)continue;
            int part=i.when<live?0:i.when<finish?1:2;
            if(i.bucket!="disk-other"&&i.bucket!="other"&&i.bucket!="unknown"&&i.bucket!="ipc"&&i.bucket!="ambiguous")add(part,i);
            auto& row=grouped[make_tuple(part,i.pid,i.bucket,i.flags)];row.ops++;row.bytes+=i.size;
            if(part==1 && i.bucket!="unknown"&&i.bucket!="ambiguous"&&i.bucket!="other"&&i.bucket!="disk-other"&&i.bucket!="ipc"){
                auto& bin=bins[make_tuple((i.when-live)/(freq.QuadPart*30),i.bucket,i.pid==4,i.flags)];
                ++bin.ops;bin.bytes+=i.size;
            }
        }
        for(auto& [key,g]:report){
            for(auto& [index,v]:g.spans){
                sort(v.begin(),v.end());
                uint64_t hi=0;
                for(auto [lo,end]:v){if(end>hi)g.unique+=end-max(hi,lo);hi=max(hi,end);}
            }
            const auto& [phase,pid,name,paging]=key;
            cout<<"WS_COVER "<<phase<<" "<<pid<<" "<<name<<" "<<paging<<" "<<g.received<<" "<<g.unique<<" "<<g.unmapped<<" "<<g.spans.size()<<"\n";
            if(phase==-1&&(g.received!=69755||g.unique!=4096||g.unmapped!=0))ok=false;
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
