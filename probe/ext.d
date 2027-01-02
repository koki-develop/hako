#pragma D option quiet
syscall::__mac_syscall:entry /arg1 == 5/
{
  this->class = *(user_addr_t *)copyin(arg2, 8);
  this->path = *(user_addr_t *)copyin(arg2 + 16, 8);
}
syscall::__mac_syscall:entry /arg1 == 5 && this->path != 0/
{
  printf("EXT %d.%03d %s %d [%s] [%s]\n", walltimestamp / 1000000000, (walltimestamp / 1000000) % 1000,
    execname, pid, this->class ? copyinstr(this->class) : "", copyinstr(this->path));
}
