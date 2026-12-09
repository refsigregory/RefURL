package com.refurl;

import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;
import org.springframework.boot.context.properties.ConfigurationPropertiesScan;

@SpringBootApplication
@ConfigurationPropertiesScan
public class RefUrlApplication {

    public static void main(String[] args) {
        SpringApplication.run(RefUrlApplication.class, args);
    }
}
