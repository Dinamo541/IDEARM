use idearm_emu8086::CpuRegisters;

#[test]
fn sixteen_bit_and_eight_bit_general_purpose_registers() {
    let mut regs = CpuRegisters::new();
    regs.ax = 0x1234;
    assert_eq!(regs.ah(), 0x12);
    assert_eq!(regs.al(), 0x34);

    regs.set_ah(0xAB);
    assert_eq!(regs.ax, 0xAB34);
    regs.set_al(0xCD);
    assert_eq!(regs.ax, 0xABCD);

    regs.bx = 0x5678;
    assert_eq!(regs.bh(), 0x56);
    assert_eq!(regs.bl(), 0x78);

    regs.cx = 0x9ABC;
    assert_eq!(regs.ch(), 0x9A);
    assert_eq!(regs.cl(), 0xBC);

    regs.dx = 0xDEF0;
    assert_eq!(regs.dh(), 0xDE);
    assert_eq!(regs.dl(), 0xF0);
}

#[test]
fn register_indices() {
    let mut regs = CpuRegisters::new();
    for index in 0..8 {
        regs.set_reg16(index, 0x1000 + u16::from(index));
        assert_eq!(regs.reg16(index), 0x1000 + u16::from(index));
    }
    assert_eq!(regs.ax, 0x1000);
    assert_eq!(regs.cx, 0x1001);
    assert_eq!(regs.dx, 0x1002);
    assert_eq!(regs.bx, 0x1003);
    assert_eq!(regs.sp, 0x1004);
    assert_eq!(regs.bp, 0x1005);
    assert_eq!(regs.si, 0x1006);
    assert_eq!(regs.di, 0x1007);
}

#[test]
fn flags() {
    let mut regs = CpuRegisters::new();
    assert!(!regs.cf());
    assert!(!regs.zf());
    assert!(regs.if_flag(), "IF starts set");

    regs.set_cf(true);
    regs.set_zf(true);
    regs.set_sf(true);
    regs.set_of(true);
    regs.set_af(true);
    regs.set_pf(true);
    regs.set_df(true);

    assert!(regs.cf());
    assert!(regs.zf());
    assert!(regs.sf());
    assert!(regs.of());
    assert!(regs.af());
    assert!(regs.pf());
    assert!(regs.df());

    let state = regs.to_register_state();
    assert!(state.cf());
    assert!(state.zf());
    assert!(state.sf());
    assert!(state.of());
}
