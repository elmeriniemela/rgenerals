// Harness for extracted EA routines. See generate.py and ../../docs/NOTICE.md.
// No engine logic is reimplemented here; vectors exercise the extracted functions.
static void fp_mode() {
    asm volatile("fninit");
    uint16_t control;
    asm volatile("fnstcw %0" : "=m"(control));
    control &= ~0x0f00; // PC_24 and RC_NEAR, as GameLogic::setFPMode.
    asm volatile("fldcw %0" : : "m"(control));
}
static uint32_t bits(float f) { return std::bit_cast<uint32_t>(f); }
static void state(const uint32_t* s) {
    std::cout << "[";
    for (int i=0;i<6;i++) { if(i) std::cout << ","; std::cout << s[i]; }
    std::cout << "]";
}
static void rng_case(uint32_t seed, const uint32_t* custom=nullptr) {
    uint32_t s[6]; seedRandom(seed,s);
    if(custom) std::memcpy(s,custom,sizeof(s));
    std::cout << "{\"seed\":" << seed << ",\"custom_state\":" << (custom ? "true" : "false") << ",\"initial\":"; state(s);
    std::cout << ",\"values\":[";
    for(int i=0;i<64;i++) { if(i)std::cout << ","; std::cout << randomValue(s); }
    std::cout << "],\"state\":"; state(s);
    CRC crc; crc.computeCRC(s,sizeof(s));
    std::cout << ",\"state_crc\":" << crc.get() << "}";
}
int main() {
    fp_mode();
    std::cout << "{\"rng\":[";
    bool first=true;
    for(uint32_t seed : {0u,1u,42u,0xffffffffu}) { if(!first)std::cout << ","; first=false; rng_case(seed); }
    uint32_t zero[6]={}, ones[6]={0xffffffffu,0xffffffffu,0xffffffffu,0xffffffffu,0xffffffffu,0xffffffffu};
    std::cout << ","; rng_case(0,zero); std::cout << ","; rng_case(0,ones);
    std::cout << "],\"ranges\":[";
    first=true;
    for(auto bounds : std::vector<std::pair<int32_t,int32_t>>{{0,1},{-50,50},{7,7},{INT32_MIN,INT32_MAX}}) {
        if(!first) std::cout << ","; first=false;
        seedRandom(42,theGameLogicSeed);
        std::cout << "{\"lo\":" << bounds.first << ",\"hi\":" << bounds.second << ",\"values\":[";
        for(int i=0;i<16;i++) { if(i)std::cout << ","; std::cout << GetGameLogicRandomValue(bounds.first,bounds.second,nullptr,0); }
        std::cout << "],\"state\":"; state(theGameLogicSeed); std::cout << "}";
    }
    std::cout << "],\"reals\":[";
    first=true;
    for(auto bounds : std::vector<std::pair<float,float>>{{0,1},{-10.5f,700},{1,1},{3,-1},{1,1.000001f}}) {
        if(!first)std::cout << ","; first=false;
        seedRandom(42,theGameLogicSeed);
        std::cout << "{\"lo_bits\":" << bits(bounds.first) << ",\"hi_bits\":" << bits(bounds.second) << ",\"bits\":[";
        for(int i=0;i<64;i++) { if(i)std::cout << ","; std::cout << bits(GetGameLogicRandomValueReal(bounds.first,bounds.second,nullptr,0)); }
        std::cout << "],\"state\":"; state(theGameLogicSeed); std::cout << "}";
    }
    std::cout << "],\"checksums\":[";
    for(int size=0;size<=256;size++) {
        if(size)std::cout << ",";
        std::vector<uint8_t> data(size); for(int i=0;i<size;i++)data[i]=uint8_t(i*37+11);
        CRC crc; crc.computeCRC(data.data(),size);
        XferCRC full; full.xferImplementation(data.data(),size);
        XferCRC chunks; for(int i=0;i<size;i+=3) chunks.xferImplementation(data.data()+i,std::min(3,size-i));
        std::cout << "{\"size\":" << size << ",\"crc\":" << crc.get() << ",\"xfer\":" << full.getCRC() << ",\"xfer_chunks\":" << chunks.getCRC() << "}";
    }
    std::cout << "],\"numeric\":[";
    first=true;
    for(float value : {0.0f,-0.0f,0.1f,-0.1f,0.5f,-0.5f,1.5f,2.5f,-1.5f,-2.5f,10000.75f,-10000.75f,16777218.0f,2147483648.0f,-2147483648.0f,std::numeric_limits<float>::infinity(),std::numeric_limits<float>::quiet_NaN(),std::numeric_limits<float>::denorm_min(),
                       1.0f,2.0f,3.0f,60.0f,-1.0f,-2.0f,-60.0f,0.99999994f,1.0000001f,-0.99999994f,-1.0000001f,8388607.5f,8388608.0f,16777216.0f,-8388608.5f,4294967296.0f,1e-30f,-1e-30f}) {
        if(!first)std::cout << ","; first=false;
        int32_t nearest; asm volatile("flds %1; fistpl %0" : "=m"(nearest) : "m"(value) : "st");
        std::cout << "{\"bits\":" << bits(value) << ",\"nearest\":" << nearest << ",\"chop\":" << WWMath::Float_To_Int_Chop(value) << ",\"floor\":" << WWMath::Float_To_Int_Floor(value)
                  << ",\"fast_trunc\":" << bits(fast_float_trunc(value)) << ",\"fast_ceil\":" << (int32_t)REAL_TO_INT_CEIL(value) << ",\"fast_floor\":" << (int32_t)REAL_TO_INT_FLOOR(value) << "}";
    }
    std::cout << "],\"ini_int\":[";
    first=true;
    for(const char* token : {"0","+12ms","-12suffix","2147483647","-2147483648","  42","0x10"}) {
        if(!first)std::cout << ","; first=false;
        std::cout << "{\"token\":\"" << token << "\",\"signed\":" << INI::scanInt(token) << ",\"unsigned\":" << INI::scanUnsignedInt(token) << "}";
    }
    std::cout << "],\"ini_real\":[";
    first=true;
    for(const char* token : {"0","-0",".5","-1.25ms","1e-3","25%","3.141592653589793","16777217","-1.23456789e-20"}) {
        if(!first)std::cout << ","; first=false;
        std::cout << "{\"token\":\"" << token << "\",\"bits\":" << bits(INI::scanReal(token)) << ",\"percent_bits\":" << bits(INI::scanPercentToReal(token)) << "}";
    }
    std::cout << "],\"ini_lines\":[";
    auto hex = [](const std::string& text) { const char* digits="0123456789abcdef"; std::string out; for(unsigned char c:text){out+=digits[c>>4];out+=digits[c&15];}return out; };
    first=true;
    for(const char* input : {"GameData\r\n Speed = 25% ; comment\r\nEnd\r\n", "Name = \"a;b\"\n", "x = a:b\nNext\\Thing\t= 12\n", "\n; comment\nOnly = final"}) {
        if(!first)std::cout << ",";first=false;
        MemoryFile file(input); INI reader(&file);
        std::cout << "{\"input_hex\":\"" << hex(input) << "\",\"lines\":[";
        bool firstline=true;
        while(!reader.m_endOfFile) {
            reader.readLine();
            if(!firstline)std::cout << ",";firstline=false;
            std::cout << "{\"text_hex\":\"" << hex(reader.m_buffer) << "\",\"tokens\":[";
            bool firsttoken=true;
            for(char* token=std::strtok(reader.m_buffer," \n\r\t=");token;token=std::strtok(nullptr," \n\r\t=")) {
                if(!firsttoken)std::cout << ",";firsttoken=false;std::cout << std::quoted(token);
            }
            std::cout << "]}";
        }
        std::cout << "]}";
    }
    std::cout << "]}\n";
}
