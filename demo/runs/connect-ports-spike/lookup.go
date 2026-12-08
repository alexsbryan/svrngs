package main

import (
	"fmt"
	"net"
)

func main() {
	a, err := net.LookupHost("abc.localhost")
	fmt.Println(a, err)
}
